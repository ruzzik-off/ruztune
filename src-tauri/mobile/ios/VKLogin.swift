import UIKit
import WebKit

final class VKLogin: UIViewController, WKNavigationDelegate {
    private weak var player: WKWebView?
    private let authorize = "https://oauth.vk.com/authorize?client_id=6463690&display=page&redirect_uri=https://oauth.vk.com/blank.html&scope=audio,offline&response_type=token&revoke=1&v=5.131"

    init(player: WKWebView) {
        self.player = player
        super.init(nibName: nil, bundle: nil)
    }

    required init?(coder: NSCoder) { return nil }

    override func loadView() {
        title = "VK ID"
        navigationItem.leftBarButtonItem = UIBarButtonItem(barButtonSystemItem: .cancel,
                                                           target: self, action: #selector(cancel))
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        let web = WKWebView(frame: .zero, configuration: config)
        view = web
        web.navigationDelegate = self
        web.load(URLRequest(url: URL(string: authorize)!))
    }

    @objc private func cancel() { dismiss(animated: true) }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        guard action.targetFrame?.isMainFrame == true,
              let url = action.request.url,
              let parts = URLComponents(url: url, resolvingAgainstBaseURL: false),
              parts.scheme == "https", parts.host == "oauth.vk.com",
              parts.user == nil, parts.password == nil, (parts.port ?? 443) == 443,
              parts.percentEncodedPath == "/blank.html",
              let fragment = parts.percentEncodedFragment else {
            decisionHandler(.allow)
            return
        }
        decisionHandler(.cancel)
        var params = URLComponents()
        params.percentEncodedQuery = fragment
        guard let token = params.queryItems?.first(where: { $0.name == "access_token" })?.value,
              !token.isEmpty else {
            cancel()
            return
        }
        webView.navigationDelegate = nil
        dismiss(animated: true) { [weak player = self.player] in
            player?.callAsyncJavaScript(
                "window.dispatchEvent(new CustomEvent('ruztune-vk-token', {detail: {token}}))",
                arguments: ["token": token], in: nil, in: .page, completionHandler: nil)
        }
    }
}
