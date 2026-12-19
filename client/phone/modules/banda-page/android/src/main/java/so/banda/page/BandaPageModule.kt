package so.banda.page

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.webkit.MimeTypeMap
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import expo.modules.kotlin.AppContext
import expo.modules.kotlin.functions.Queues
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import expo.modules.kotlin.viewevent.EventDispatcher
import expo.modules.kotlin.views.ExpoView
import java.io.ByteArrayInputStream
import java.io.IOException
import java.util.Collections
import java.util.WeakHashMap
import java.security.SecureRandom
import org.json.JSONObject

/** The page's one origin in the app: no host of the network's, so
 * nothing but the app answers for it. An https origin, so the WebView
 * takes it for a secure context. */
private const val HOST = "page.banda.invalid"
private const val ORIGIN = "https://$HOST"

/** The object the main document writes its lines to. */
private const val LINES = "bandaPhoneLine"

/**
 * The page's view (ADR 0202, decisions 2 and 6). Its WebView reads the
 * page's files from the app's assets at `ORIGIN` and from nowhere else,
 * leaves that origin for no link, and gives its bridge to the main
 * document alone: a new token is written into each load of it, and only
 * what the main frame writes is handed on.
 */
@SuppressLint("ViewConstructor", "SetJavaScriptEnabled")
class BandaPageView(context: Context, appContext: AppContext) : ExpoView(context, appContext) {
  private val onLoad by EventDispatcher()
  private val onSays by EventDispatcher()
  private val onGone by EventDispatcher()

  private var web: WebView? = null
  private var route = ""
  /** The token of the main document now. */
  private var token = ""

  private val client = object : WebViewClient() {
    override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
      // What is not the page's own is the network's, as an image a
      // message shows.
      if (request.url.host != HOST) return null
      if (request.url.scheme != "https" || request.method != "GET") return none()
      val path = request.url.path?.trimStart('/').orEmpty().ifEmpty { "index.html" }
      return if (path == "index.html" && request.isForMainFrame) document() else file(path)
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
    // A WebView too old for the listener gets no page: the frame asks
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
    // The object is given to documents of the page's origin alone, so a
    // sandboxed document and another origin's have none; a nested
    // document of the page's origin has it and is not heard.
    WebViewCompat.addWebMessageListener(made, LINES, setOf(ORIGIN)) { _, message, _, isMainFrame, _ ->
      val line = message.data
      if (isMainFrame && line != null) onSays(mapOf("line" to line))
    }
    addView(made, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
    web = made
    views.add(this)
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

  /** The main document, with a new token written before its scripts:
   * each load of it is told, and ends the one before. */
  private fun document(): WebResourceResponse {
    val html = try {
      context.assets.open("page/index.html").bufferedReader().use { it.readText() }
    } catch (_: IOException) {
      return none()
    }
    val bytes = ByteArray(24).also { SecureRandom().nextBytes(it) }
    val made = bytes.joinToString("") { "%02x".format(it) }
    // This runs on a thread of the WebView's; the view's own state is the main thread's.
    post {
      token = made
      onLoad(mapOf("token" to made))
    }
    val script = "<script>window.bandaPhone={token:\"$made\",hears:null,say:function(line){$LINES.postMessage(line)}};document.currentScript.remove()</script>"
    val at = Regex("<head[^>]*>", RegexOption.IGNORE_CASE).find(html)?.range?.last?.plus(1) ?: return none()
    val whole = html.substring(0, at) + script + html.substring(at)
    return WebResourceResponse(
      "text/html", "utf-8", 200, "OK",
      // Never kept: a document kept would carry an old token.
      mapOf("Cache-Control" to "no-store"),
      ByteArrayInputStream(whole.toByteArray())
    )
  }

  fun route(next: String) {
    if (next == route) return
    route = next
    show()
  }

  private fun show() {
    web?.loadUrl("$ORIGIN/index.html#$route")
  }

  /** Writes `line` to the main document, if it is still the one of `of`. */
  fun say(of: String, line: String) {
    if (of != token || of.isEmpty()) return
    val quoted = JSONObject.quote(line)
    web?.evaluateJavascript(
      "(function(p){p&&p.token===\"$of\"&&p.hears&&p.hears($quoted)})(window.bandaPhone)", null
    )
  }

  private fun forget() {
    token = ""
    web?.let {
      removeView(it)
      it.destroy()
    }
    web = null
  }

  fun close() {
    views.remove(this)
    forget()
  }

  companion object {
    /** The views there are: a line finds its document by its token. */
    val views: MutableSet<BandaPageView> = Collections.newSetFromMap(WeakHashMap())

    /** Whether this phone's WebView gives a listener to one origin and
     * says which frame wrote: the bridge's border to the main document. */
    fun able() = WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)
  }
}

class BandaPageModule : Module() {
  override fun definition() = ModuleDefinition {
    Name("BandaPage")

    // A line for the document of `token`, in whichever view it is.
    AsyncFunction("say") { token: String, line: String ->
      BandaPageView.views.forEach { it.say(token, line) }
    }.runOnQueue(Queues.MAIN)

    Function("able") { BandaPageView.able() }

    View(BandaPageView::class) {
      Events("onLoad", "onSays", "onGone")
      Prop("route") { view: BandaPageView, route: String -> view.route(route) }
      OnViewDestroys { view: BandaPageView -> view.close() }
    }
  }
}
