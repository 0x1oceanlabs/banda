package so.banda.page

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.view.MotionEvent
import android.view.ViewConfiguration
import android.webkit.MimeTypeMap
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebMessageCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import expo.modules.kotlin.AppContext
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import expo.modules.kotlin.viewevent.EventDispatcher
import expo.modules.kotlin.views.ExpoView
import java.io.ByteArrayInputStream
import java.io.IOException

/** The page's one origin in the app: no host of the network's, so
 * nothing but the app answers for it. An https origin, so the WebView
 * takes it for a secure context. */
private const val HOST = "page.banda.invalid"
private const val ORIGIN = "https://$HOST"

/** The object the main document writes its lines to, and the one it
 * says its token to as it begins. */
private const val LINES = "bandaPhoneLine"
private const val LOADS = "bandaPhoneLoad"

/** A token as `BEGINS` makes it: 24 bytes as hex. */
private val TOKEN = Regex("[0-9a-f]{48}")

/** Run at the start of each document of the page's origin: in the main
 * one it makes the document's token and the bridge's object, and says
 * the token to the app. A nested document of that origin gets no bridge,
 * as on iOS, and what it posts by itself is not heard: the WebView says
 * which frame wrote, so a load of the main frame is told in that
 * document itself, and no request a nested one makes can pass for one. */
private const val BEGINS = """
  (function () {
    if (window !== window.top) return
    var token = Array.from(crypto.getRandomValues(new Uint8Array(24)), function (byte) {
      return ("0" + byte.toString(16)).slice(-2)
    }).join("")
    window.bandaPhone = {
      token: token,
      hears: null,
      say: function (line) { $LINES.postMessage(line) }
    }
    // What the app writes back comes with the token it is meant for
    // before it: a line for a document before this one is dropped.
    $LOADS.onmessage = function (event) {
      var bridge = window.bandaPhone
      if (event.data.slice(0, token.length) === token && bridge.hears)
        bridge.hears(event.data.slice(token.length))
    }
    $LOADS.postMessage(token)
  })()
"""

/**
 * The page's view (ADR 0202, decisions 2 and 6). Its WebView reads the
 * page's files from the app's assets at `ORIGIN` and from nowhere else,
 * leaves that origin for no link, and gives its bridge to the main
 * document alone: each load of it makes a new token, and only what the
 * main frame writes is handed on.
 */
@SuppressLint("ViewConstructor", "SetJavaScriptEnabled")
class BandaPageView(context: Context, appContext: AppContext) : ExpoView(context, appContext) {
  private val onLoad by EventDispatcher()
  private val onSays by EventDispatcher()
  private val onGone by EventDispatcher()

  private var web: WebView? = null
  private var route = ""
  /** The token of the main document now, and the way back to it. */
  private var token = ""
  private var back: JavaScriptReplyProxy? = null

  // The horizontal ScrollView sees a move before its child does. Give
  // the page the first move, even when a finger drifts sideways (#4531).
  private val drag = PageDrag(ViewConfiguration.get(context).scaledTouchSlop) { keep ->
    parent?.requestDisallowInterceptTouchEvent(keep)
  }

  override fun dispatchTouchEvent(event: MotionEvent): Boolean {
    when (event.actionMasked) {
      MotionEvent.ACTION_DOWN -> drag.start(event.x, event.y)
      MotionEvent.ACTION_MOVE -> drag.move(event.x, event.y)
      MotionEvent.ACTION_POINTER_DOWN -> drag.keep()
      MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> drag.end()
    }
    return super.dispatchTouchEvent(event)
  }

  private val client = object : WebViewClient() {
    override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
      // What is not the page's own is the network's, as an image a
      // message shows.
      if (request.url.host != HOST) return null
      if (request.url.scheme != "https" || request.method != "GET") return none()
      return file(request.url.path?.trimStart('/').orEmpty().ifEmpty { "index.html" })
    }

    /** No link leaves the page's origin in this view. */
    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
      request.isForMainFrame && !(request.url.scheme == "https" && request.url.host == HOST)

    /** What `shouldOverrideUrlLoading` is not asked of, as a form's
     * POST: a document of another origin that starts in the main frame
     * is stopped, and the page shown again. */
    override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
      if (url.startsWith("$ORIGIN/")) return
      view.stopLoading()
      show()
    }

    override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
      // Its renderer died: the document's sockets end, and this view
      // shows nothing more. Whether the page loads anew, in a new view,
      // is the frame's (`deaths` in `src/page.ts`).
      forget()
      onGone(mapOf())
      return true
    }
  }

  init {
    // A WebView too old for the bridge gets no page: the frame asks
    // `able` first, and says so.
    if (able()) make()
  }

  private fun make() {
    val made = WebView(context)
    made.settings.javaScriptEnabled = true
    made.settings.domStorageEnabled = true
    // Nothing of the phone's files: the page is read through `page()` alone.
    made.settings.allowFileAccess = false
    made.settings.allowContentAccess = false
    made.setBackgroundColor(0)
    made.webViewClient = client
    // The objects are given to documents of the page's origin alone, so
    // a sandboxed document and another origin's have none; a nested
    // document of the page's origin has them and is not heard.
    WebViewCompat.addWebMessageListener(made, LINES, setOf(ORIGIN)) { _, message, _, isMainFrame, _ ->
      // Only a string is read: `data` throws on a message of bytes.
      if (isMainFrame && message.type == WebMessageCompat.TYPE_STRING)
        message.data?.let { onSays(mapOf("line" to it)) }
    }
    // A load of the main document began, with the token it made: it ends
    // the one before. Only a token of `BEGINS`' shape is one, and a
    // document that says its own again begins nothing.
    WebViewCompat.addWebMessageListener(made, LOADS, setOf(ORIGIN)) { _, message, _, isMainFrame, reply ->
      val began = if (message.type == WebMessageCompat.TYPE_STRING) message.data else null
      if (isMainFrame && began != null && began != token && TOKEN.matches(began)) {
        token = began
        back = reply
        onLoad(mapOf("token" to began))
      }
    }
    WebViewCompat.addDocumentStartJavaScript(made, BEGINS, setOf(ORIGIN))
    addView(made, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
    web = made
  }

  private fun none() = WebResourceResponse("text/plain", "utf-8", 404, "Not Found", mapOf(), ByteArrayInputStream(ByteArray(0)))

  /** A file of the page's, by its path: no `..` leaves its folder. */
  private fun file(path: String): WebResourceResponse {
    if (path.split('/').any { it == ".." || it.isEmpty() }) return none()
    return try {
      val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(path.substringAfterLast('.', ""))
        ?: when (path.substringAfterLast('.', "")) {
          "js", "mjs" -> "text/javascript"
          "wasm" -> "application/wasm"
          "webmanifest" -> "application/manifest+json"
          else -> "application/octet-stream"
        }
      WebResourceResponse(type, null, context.assets.open("page/$path"))
    } catch (_: IOException) {
      none()
    }
  }

  fun route(next: String) {
    if (next == route) return
    route = next
    show()
  }

  private fun show() {
    web?.loadUrl("$ORIGIN/index.html#$route")
  }

  /** Writes `line` to the main document, if it is still the one of `of`.
   * The line goes as a message to that frame, never as a script's text. */
  fun say(of: String, line: String) {
    if (of != token || of.isEmpty()) return
    back?.postMessage(of + line)
  }

  private fun forget() {
    token = ""
    back = null
    web?.let {
      removeView(it)
      it.destroy()
    }
    web = null
  }

  fun close() = forget()

  companion object {
    /** Whether this phone's WebView gives a listener to one origin and
     * says which frame wrote, and runs a script as a document begins:
     * the bridge's border to the main document. */
    fun able() = WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER) &&
      WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)
  }
}

class BandaPageModule : Module() {
  override fun definition() = ModuleDefinition {
    Name("BandaPage")

    Function("able") { BandaPageView.able() }

    View(BandaPageView::class) {
      Events("onLoad", "onSays", "onGone")
      Prop("route") { view: BandaPageView, route: String -> view.route(route) }
      // A line for the view's main document, if it still carries `token`:
      // a view's function runs on the main thread.
      AsyncFunction("say") { view: BandaPageView, token: String, line: String ->
        view.say(token, line)
      }
      OnViewDestroys { view: BandaPageView -> view.close() }
    }
  }
}
