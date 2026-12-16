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

final class ProviderLogin: UIViewController, WKNavigationDelegate {
    private weak var player: WKWebView?
    private weak var webViewRef: WKWebView?
    private let provider: String
    private let startUrl: URL
    private var pollTimer: Timer?
    private var delivered = false

    init(player: WKWebView, provider: String, startUrl: URL) {
        self.player = player
        self.provider = provider
        self.startUrl = startUrl
        super.init(nibName: nil, bundle: nil)
    }

    required init?(coder: NSCoder) { return nil }

    deinit {
        pollTimer?.invalidate()
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        pollTimer?.invalidate()
        pollTimer = nil
    }

    override func loadView() {
        switch provider {
        case "yandex": title = "Яндекс ID"
        case "soundcloud": title = "SoundCloud"
        default: title = "Вход"
        }
        navigationItem.leftBarButtonItem = UIBarButtonItem(barButtonSystemItem: .cancel,
                                                           target: self, action: #selector(cancel))
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        let web = WKWebView(frame: .zero, configuration: config)
        view = web
        webViewRef = web
        web.navigationDelegate = self
        web.load(URLRequest(url: startUrl))

        if provider == "soundcloud" {
            pollTimer = Timer.scheduledTimer(withTimeInterval: 0.7, repeats: true) { [weak self] _ in
                self?.checkSoundCloudCookies()
            }
        }
    }

    @objc private func cancel() {
        pollTimer?.invalidate()
        pollTimer = nil
        dismiss(animated: true)
    }

    private func deliver(token: String) {
        guard !delivered, !token.isEmpty else { return }
        delivered = true
        pollTimer?.invalidate()
        pollTimer = nil
        webViewRef?.navigationDelegate = nil
        let prov = self.provider
        dismiss(animated: true) { [weak player = self.player] in
            player?.callAsyncJavaScript(
                "window.dispatchEvent(new CustomEvent('ruztune-provider-auth', {detail: {provider, token}}))",
                arguments: ["provider": prov, "token": token], in: nil, in: .page, completionHandler: nil)
        }
    }

    private func inspectYandex(url: URL?) -> Bool {
        guard provider == "yandex",
              let url = url,
              let parts = URLComponents(url: url, resolvingAgainstBaseURL: false),
              parts.scheme == "https",
              let host = parts.host?.lowercased(),
              ["music.yandex.ru", "oauth.yandex.ru", "music.yandex.com", "oauth.yandex.com"].contains(host),
              let fragment = parts.percentEncodedFragment else {
            return false
        }
        var params = URLComponents()
        params.percentEncodedQuery = fragment
        guard let token = params.queryItems?.first(where: { $0.name == "access_token" })?.value,
              !token.isEmpty else {
            return false
        }
        deliver(token: token)
        return true
    }

    private func checkSoundCloudCookies() {
        guard provider == "soundcloud", !delivered, let web = webViewRef else { return }
        web.configuration.websiteDataStore.httpCookieStore.getAllCookies { [weak self] cookies in
            guard let self = self, !self.delivered else { return }
            if let hit = cookies.first(where: { $0.name == "oauth_token" && !$0.value.isEmpty }) {
                DispatchQueue.main.async {
                    self.deliver(token: hit.value)
                }
            }
        }
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        if action.targetFrame?.isMainFrame == true && inspectYandex(url: action.request.url) {
            decisionHandler(.cancel)
            return
        }
        decisionHandler(.allow)
    }

    func webView(_ webView: WKWebView, didReceiveServerRedirectForProvisionalNavigation navigation: WKNavigation!) {
        _ = inspectYandex(url: webView.url)
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        if provider == "yandex" {
            _ = inspectYandex(url: webView.url)
        } else if provider == "soundcloud" {
            checkSoundCloudCookies()
        }
    }
}
