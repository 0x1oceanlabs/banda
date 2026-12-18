import ExpoModulesCore
import Foundation
import WebKit

/// The page's one origin in the app: the scheme is the app's own, so
/// nothing but the app answers for it.
private let scheme = "banda-page"
private let origin = "\(scheme)://app"

/// The handler the main document writes its lines to.
private let lines = "bandaPhoneLine"

/// WebKit keeps its handlers strongly: this one keeps the view weakly.
private final class Hears: NSObject, WKScriptMessageHandler, WKURLSchemeHandler {
  weak var view: BandaPageView?

  func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
    // Every document has the handler; only the main frame's is heard.
    guard message.frameInfo.isMainFrame, let line = message.body as? String else { return }
    view?.onSays(["line": line])
  }

  func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {
    guard let view, let url = task.request.url else {
      return task.didFailWithError(URLError(.fileDoesNotExist))
    }
    view.serve(url, main: task.request.mainDocumentURL == url, to: task)
  }

  func webView(_ webView: WKWebView, stop task: WKURLSchemeTask) {}
}

/// The page's view (ADR 0202, decisions 2 and 6). Its WKWebView reads
/// the page's files from the app's bundle at the app's own scheme and
/// from nowhere else, leaves that origin for no link, and gives its
/// bridge to the main document alone: a new token is written into each
/// load of it, and only what the main frame writes is handed on.
final class BandaPageView: ExpoView, WKNavigationDelegate {
  let onLoad = EventDispatcher()
  let onSays = EventDispatcher()
  let onGone = EventDispatcher()

  private let hears = Hears()
  private var web: WKWebView!
  private var route = ""
  /// The token of the main document now.
  private var token = ""

  /// The views there are: a line finds its document by its token.
  static let views = NSHashTable<BandaPageView>.weakObjects()

  required init(appContext: AppContext? = nil) {
    super.init(appContext: appContext)
    hears.view = self
    let config = WKWebViewConfiguration()
    config.setURLSchemeHandler(hears, forURLScheme: scheme)
    config.userContentController.add(hears, name: lines)
    web = WKWebView(frame: bounds, configuration: config)
    web.navigationDelegate = self
    web.isOpaque = false
    web.backgroundColor = .clear
    web.scrollView.backgroundColor = .clear
    web.scrollView.contentInsetAdjustmentBehavior = .never
    web.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    addSubview(web)
    BandaPageView.views.add(self)
  }

  private static let folder: URL? = {
    guard let bundle = Bundle.main.url(forResource: "BandaPage", withExtension: "bundle") else { return nil }
    return bundle.appendingPathComponent("page", isDirectory: true).standardizedFileURL
  }()

  private func answer(_ task: WKURLSchemeTask, _ url: URL, _ status: Int, _ type: String, _ body: Data) {
    let headers = ["Content-Type": type, "Content-Length": "\(body.count)", "Cache-Control": "no-store"]
    guard let response = HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: headers) else {
      return task.didFailWithError(URLError(.badServerResponse))
    }
    task.didReceive(response)
    task.didReceive(body)
    task.didFinish()
  }

  /// A file of the page's, by its path: none outside its folder. The
  /// main document is given a new token before its scripts: each load
  /// of it is told, and ends the one before.
  fileprivate func serve(_ url: URL, main: Bool, to task: WKURLSchemeTask) {
    let path = url.path.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
    let name = path.isEmpty ? "index.html" : path
    guard url.host == "app", task.request.httpMethod == "GET", let folder = BandaPageView.folder else {
      return answer(task, url, 404, "text/plain", Data())
    }
    let file = folder.appendingPathComponent(name).standardizedFileURL
    guard file.path.hasPrefix(folder.path + "/"), let data = try? Data(contentsOf: file) else {
      return answer(task, url, 404, "text/plain", Data())
    }
    guard name == "index.html", main else {
      return answer(task, url, 200, BandaPageView.type(of: file.pathExtension), data)
    }
    var bytes = [UInt8](repeating: 0, count: 24)
    guard SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes) == errSecSuccess,
      let html = String(data: data, encoding: .utf8),
      let head = html.range(of: "<head[^>]*>", options: [.regularExpression, .caseInsensitive])
    else {
      return answer(task, url, 404, "text/plain", Data())
    }
    let made = bytes.map { String(format: "%02x", $0) }.joined()
    token = made
    onLoad(["token": made])
    let script =
      "<script>window.bandaPhone={token:\"\(made)\",hears:null,say:function(line){webkit.messageHandlers.\(lines).postMessage(line)}};document.currentScript.remove()</script>"
    let whole = html.replacingCharacters(in: head.upperBound..<head.upperBound, with: script)
    answer(task, url, 200, "text/html; charset=utf-8", Data(whole.utf8))
  }

  private static func type(of ext: String) -> String {
    switch ext.lowercased() {
    case "html": return "text/html; charset=utf-8"
    case "js", "mjs": return "text/javascript; charset=utf-8"
    case "css": return "text/css; charset=utf-8"
    case "json", "map": return "application/json"
    case "webmanifest": return "application/manifest+json"
    case "svg": return "image/svg+xml"
    case "png": return "image/png"
    case "jpg", "jpeg": return "image/jpeg"
    case "webp": return "image/webp"
    case "ico": return "image/x-icon"
    case "woff2": return "font/woff2"
    case "woff": return "font/woff"
    case "ttf": return "font/ttf"
    case "wasm": return "application/wasm"
    case "mp3": return "audio/mpeg"
    case "ogg": return "audio/ogg"
    case "wav": return "audio/wav"
    default: return "application/octet-stream"
    }
  }

  func show(_ next: String) {
    if next == route { return }
    route = next
    load()
  }

  private func load() {
    guard let url = URL(string: "\(origin)/index.html#\(route)") else { return }
    web.load(URLRequest(url: url))
  }

  /// Writes `line` to the main document, if it is still the one of `of`.
  func say(_ of: String, _ line: String) {
    guard !of.isEmpty, of == token,
      let quoted = try? JSONSerialization.data(withJSONObject: [line]),
      let list = String(data: quoted, encoding: .utf8)
    else { return }
    web.evaluateJavaScript(
      "(function(p,l){p&&p.token===\"\(of)\"&&p.hears&&p.hears(l[0])})(window.bandaPhone,\(list))",
      completionHandler: nil)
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

  /// Its process died: the document's sockets end, and the page starts anew.
  func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
    token = ""
    onGone([:])
    load()
  }
}

public class BandaPageModule: Module {
  public func definition() -> ModuleDefinition {
    Name("BandaPage")

    // A line for the document of `token`, in whichever view it is.
    AsyncFunction("say") { (token: String, line: String) in
      for view in BandaPageView.views.allObjects { view.say(token, line) }
    }.runOnQueue(.main)

    View(BandaPageView.self) {
      Events("onLoad", "onSays", "onGone")
      Prop("route") { (view: BandaPageView, route: String) in view.show(route) }
    }
  }
}
