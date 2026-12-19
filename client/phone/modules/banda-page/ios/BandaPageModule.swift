import ExpoModulesCore
import Foundation
import UniformTypeIdentifiers
import WebKit

/// The page's one origin in the app: the scheme is the app's own, so
/// nothing but the app answers for it.
private let scheme = "banda-page"
private let origin = "\(scheme)://app"

/// The handler the main document writes its lines to, and the one it
/// says its token to as it begins.
private let lines = "bandaPhoneLine"
private let loads = "bandaPhoneLoad"

/// Run at the start of each document of the main frame, and of no nested
/// one: it makes the document's token and the bridge's object, and says
/// the token to the app. So a load of the main frame is told by WebKit
/// itself, in that document, and no request a nested document makes can
/// pass for one.
private let begins = """
  (function () {
    var token = Array.from(crypto.getRandomValues(new Uint8Array(24)), function (byte) {
      return ("0" + byte.toString(16)).slice(-2)
    }).join("")
    var handlers = webkit.messageHandlers
    window.bandaPhone = {
      token: token,
      hears: null,
      say: function (line) { handlers.\(lines).postMessage(line) }
    }
    handlers.\(loads).postMessage(token)
  })()
  """

/// WebKit keeps its handlers strongly: this one keeps the view weakly.
private final class Hears: NSObject, WKScriptMessageHandler, WKURLSchemeHandler {
  weak var view: BandaPageView?

  func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
    // Every document has the handlers; only the main frame's is heard.
    guard message.frameInfo.isMainFrame, let said = message.body as? String else { return }
    if message.name == loads { view?.began(said) } else { view?.onSays(["line": said]) }
  }

  func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {
    guard let view, let url = task.request.url else {
      return task.didFailWithError(URLError(.fileDoesNotExist))
    }
    view.serve(url, to: task)
  }

  func webView(_ webView: WKWebView, stop task: WKURLSchemeTask) {}
}

/// The page's view (ADR 0202, decisions 2 and 6). Its WKWebView reads
/// the page's files from the app's bundle at the app's own scheme and
/// from nowhere else, leaves that origin for no link, and gives its
/// bridge to the main document alone: each load of it makes a new token,
/// and only what the main frame writes is handed on.
final class BandaPageView: ExpoView, WKNavigationDelegate {
  let onLoad = EventDispatcher()
  let onSays = EventDispatcher()
  let onGone = EventDispatcher()

  private let hears = Hears()
  private var web: WKWebView!
  /// The token of the main document now.
  private var token = ""

  required init(appContext: AppContext? = nil) {
    super.init(appContext: appContext)
    hears.view = self
    let config = WKWebViewConfiguration()
    config.setURLSchemeHandler(hears, forURLScheme: scheme)
    config.userContentController.add(hears, name: lines)
    config.userContentController.add(hears, name: loads)
    config.userContentController.addUserScript(
      WKUserScript(source: begins, injectionTime: .atDocumentStart, forMainFrameOnly: true))
    web = WKWebView(frame: bounds, configuration: config)
    web.navigationDelegate = self
    web.isOpaque = false
    web.backgroundColor = .clear
    web.scrollView.backgroundColor = .clear
    web.scrollView.contentInsetAdjustmentBehavior = .never
    web.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    addSubview(web)
  }

  private static let folder: URL? = {
    guard let bundle = Bundle.main.url(forResource: "BandaPage", withExtension: "bundle") else { return nil }
    return bundle.appendingPathComponent("page", isDirectory: true).standardizedFileURL
  }()

  private func answer(_ task: WKURLSchemeTask, _ url: URL, _ status: Int, _ type: String, _ body: Data) {
    let headers = ["Content-Type": type, "Content-Length": "\(body.count)"]
    guard let response = HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: headers) else {
      return task.didFailWithError(URLError(.badServerResponse))
    }
    task.didReceive(response)
    task.didReceive(body)
    task.didFinish()
  }

  /// A load of the main document began, with the token it made: it ends
  /// the one before.
  fileprivate func began(_ made: String) {
    token = made
    onLoad(["token": made])
  }

  /// A file of the page's, by its path: none outside its folder.
  fileprivate func serve(_ url: URL, to task: WKURLSchemeTask) {
    let path = url.path.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
    let name = path.isEmpty ? "index.html" : path
    guard url.host == "app", task.request.httpMethod == "GET", let folder = BandaPageView.folder,
      case let file = folder.appendingPathComponent(name).standardizedFileURL,
      file.path.hasPrefix(folder.path + "/"),
      // Mapped, not copied: a file of the page's is megabytes.
      let data = try? Data(contentsOf: file, options: .mappedIfSafe)
    else {
      return answer(task, url, 404, "text/plain", Data())
    }
    answer(task, url, 200, BandaPageView.type(of: file.pathExtension), data)
  }

  /// A file's type as the system knows it, and the few the page has that
  /// it may not.
  private static func type(of ext: String) -> String {
    let known = UTType(filenameExtension: ext)?.preferredMIMEType
    let type: String
    switch ext.lowercased() {
    case _ where known != nil: type = known!
    case "js", "mjs": type = "text/javascript"
    case "wasm": type = "application/wasm"
    case "webmanifest": type = "application/manifest+json"
    default: type = "application/octet-stream"
    }
    return type.hasPrefix("text/") ? "\(type); charset=utf-8" : type
  }

  /// Shows `route`, the fragment of the page's address.
  func route(_ next: String) {
    guard let url = URL(string: "\(origin)/index.html#\(next)") else { return }
    web.load(URLRequest(url: url))
  }

  /// Writes `line` to the main document, if it is still the one of `of`.
  /// The line goes as a value, never as a script's text.
  func say(_ of: String, _ line: String) {
    guard !of.isEmpty, of == token else { return }
    web.callAsyncJavaScript(
      "var p = window.bandaPhone; if (p && p.token === token && p.hears) p.hears(line)",
      arguments: ["token": of, "line": line], in: nil, in: .page, completionHandler: nil)
  }

  /// No link leaves the page's origin in this view.
  func webView(
    _ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
    decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
  ) {
    let main = action.targetFrame?.isMainFrame ?? true
    let own = action.request.url?.scheme == scheme && action.request.url?.host == "app"
    decisionHandler(main && !own ? .cancel : .allow)
  }

  /// Its process died: the document's sockets end, and this view shows
  /// nothing more. Whether the page loads anew, in a new view, is the
  /// frame's (`deaths` in `src/page.ts`).
  func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
    token = ""
    onGone([:])
  }
}

public class BandaPageModule: Module {
  public func definition() -> ModuleDefinition {
    Name("BandaPage")

    // Every WKWebView the app runs on keeps the bridge to the main frame.
    Function("able") { true }

    View(BandaPageView.self) {
      Events("onLoad", "onSays", "onGone")
      Prop("route") { (view: BandaPageView, route: String) in view.route(route) }
      // A line for the view's main document, if it still carries `token`.
      AsyncFunction("say") { (view: BandaPageView, token: String, line: String) in
        view.say(token, line)
      }.runOnQueue(.main)
    }
  }
}
