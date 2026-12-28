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
              parts.scheme == "https",
              (parts.host == "oauth.vk.com" || parts.host == "oauth.vk.ru"),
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
    let provider: String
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
        case "vk-qr": title = "VK ID"
        case "yandex": title = "Яндекс ID"
        case "spotify": title = "Spotify"
        case "soundcloud": title = "SoundCloud"
        case "youtube": title = "YouTube Music"
        default: title = "Вход"
        }
        navigationItem.leftBarButtonItem = UIBarButtonItem(barButtonSystemItem: .cancel,
                                                           target: self, action: #selector(cancel))
        if provider == "spotify" || provider == "vk-qr" || provider == "youtube" {
            navigationItem.rightBarButtonItem = UIBarButtonItem(title: "Safari ↗", style: .plain,
                                                                target: self, action: #selector(openInSafari))
        }
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        let web = WKWebView(frame: .zero, configuration: config)
        if provider == "youtube" || provider == "spotify" {
            web.customUserAgent = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_3 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.3 Mobile/15E148 Safari/604.1"
        }
        view = web
        webViewRef = web
        web.navigationDelegate = self
        web.load(URLRequest(url: startUrl))

        if provider == "soundcloud" || provider == "youtube" {
            pollTimer = Timer.scheduledTimer(withTimeInterval: 0.7, repeats: true) { [weak self] _ in
                guard let self = self else { return }
                if self.provider == "soundcloud" {
                    self.checkSoundCloudCookies()
                } else {
                    self.checkYouTubeCookies()
                }
            }
        }
    }

    @objc private func cancel() {
        pollTimer?.invalidate()
        pollTimer = nil
        dismiss(animated: true)
    }

    @objc private func openInSafari() {
        let target = startUrl
        pollTimer?.invalidate()
        pollTimer = nil
        dismiss(animated: true) {
            UIApplication.shared.open(target, options: [:], completionHandler: nil)
        }
    }

    private func deliver(token: String, cookie: String = "") {
        guard !delivered, !token.isEmpty else { return }
        delivered = true
        pollTimer?.invalidate()
        pollTimer = nil
        webViewRef?.navigationDelegate = nil
        let prov = self.provider
        dismiss(animated: true) { [weak player = self.player] in
            player?.callAsyncJavaScript(
                "window.dispatchEvent(new CustomEvent('ruztune-provider-auth', {detail: {provider, token, cookie}}))",
                arguments: ["provider": prov, "token": token, "cookie": cookie], in: nil, in: .page, completionHandler: nil)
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

    private func checkYouTubeCookies() {
        guard provider == "youtube", !delivered, let web = webViewRef else { return }
        guard web.url?.host?.lowercased() == "music.youtube.com" else { return }
        web.configuration.websiteDataStore.httpCookieStore.getAllCookies { [weak self] cookies in
            guard let self = self, !self.delivered else { return }
            var map = [String: String]()
            for c in cookies {
                let dom = c.domain.lowercased()
                if dom.hasSuffix("youtube.com") && !c.value.isEmpty {
                    map[c.name] = c.value
                }
            }
            let sapisid = map["__Secure-3PAPISID"] ?? map["SAPISID"] ?? map["__Secure-1PAPISID"]
            let hasSid = map["__Secure-3PSID"] != nil || map["SID"] != nil
            if let sap = sapisid, hasSid {
                let header = map.map { "\($0.key)=\($0.value)" }.joined(separator: "; ")
                DispatchQueue.main.async {
                    self.deliver(token: sap, cookie: header)
                }
            }
        }
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        if action.targetFrame?.isMainFrame == true {
            if inspectYandex(url: action.request.url) {
                decisionHandler(.cancel)
                return
            }
            if provider == "spotify",
               let u = action.request.url,
               u.scheme == "http",
               u.host == "127.0.0.1",
               u.path == "/login" {
                decisionHandler(.allow)
                return
            }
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
        } else if provider == "youtube" {
            checkYouTubeCookies()
        }
    }
}
