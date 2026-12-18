import UIKit
import AVFoundation
import MediaPlayer
import WebKit

public typealias SendCommand = @convention(c) (UnsafePointer<CChar>) -> Int32

@_cdecl("ruztune_install")
public func installPlayer(_ pointer: UnsafeMutableRawPointer, _ send: @escaping SendCommand) {
    let view = Unmanaged<WKWebView>.fromOpaque(pointer).takeUnretainedValue()
    Player.shared.install(view, send)
}

@_cdecl("ruztune_sync")
public func syncPlayer(_ json: UnsafePointer<CChar>) {
    let data = Data(bytes: json, count: strlen(json))
    guard let state = try? JSONDecoder().decode(Snapshot.self, from: data) else { return }
    DispatchQueue.main.async { Player.shared.update(state) }
}

@_cdecl("ruztune_login")
public func openLogin() {
    DispatchQueue.main.async {
        guard let view = Player.shared.view,
              let root = view.window?.rootViewController,
              root.presentedViewController == nil else { return }
        root.present(UINavigationController(rootViewController: VKLogin(player: view)), animated: true)
    }
}

@_cdecl("ruztune_clear_vk")
public func clearVkSession() {
    DispatchQueue.main.async {
        let store = WKWebsiteDataStore.default()
        store.removeData(ofTypes: WKWebsiteDataStore.allWebsiteDataTypes(), modifiedSince: Date(timeIntervalSince1970: 0)) {}
    }
}

@_cdecl("ruztune_provider_login")
public func openProviderLogin(_ providerPtr: UnsafePointer<CChar>, _ urlPtr: UnsafePointer<CChar>) {
    let provider = String(cString: providerPtr)
    let urlStr = String(cString: urlPtr)
    DispatchQueue.main.async {
        guard let url = URL(string: urlStr), url.scheme == "https" else { return }
        if provider == "spotify" {
            UIApplication.shared.open(url, options: [:], completionHandler: nil)
            return
        }
        guard let view = Player.shared.view,
              let root = view.window?.rootViewController,
              root.presentedViewController == nil else { return }
        let vc = ProviderLogin(player: view, provider: provider, startUrl: url)
        root.present(UINavigationController(rootViewController: vc), animated: true)
    }
}

@_cdecl("ruztune_clear_provider")
public func clearProviderSession(_ providerPtr: UnsafePointer<CChar>) {
    _ = String(cString: providerPtr)
    DispatchQueue.main.async {
        let store = WKWebsiteDataStore.default()
        store.removeData(ofTypes: WKWebsiteDataStore.allWebsiteDataTypes(), modifiedSince: Date(timeIntervalSince1970: 0)) {}
    }
}

@_cdecl("ruztune_open_url")
public func openExternalVkUrl(_ urlPtr: UnsafePointer<CChar>) {
    let urlStr = String(cString: urlPtr)
    DispatchQueue.main.async {
        guard let url = URL(string: urlStr),
              url.scheme == "https",
              let host = url.host?.lowercased(),
              [
                "qr.vk.ru", "id.vk.ru", "vk.ru",
                "qr.vk.com", "id.vk.com", "vk.com",
                "ya.ru", "oauth.yandex.ru", "passport.yandex.ru", "id.yandex.ru", "music.yandex.ru",
                "accounts.spotify.com",
                "soundcloud.com", "secure.soundcloud.com",
                "ruzzik-off.github.io", "github.com"
              ].contains(host) else { return }
        UIApplication.shared.open(url, options: [:], completionHandler: nil)
    }
}

@_cdecl("ruztune_download")
public func downloadTrack(_ urlPtr: UnsafePointer<CChar>, _ namePtr: UnsafePointer<CChar>) {
    let urlStr = String(cString: urlPtr)
    let filename = String(cString: namePtr)
    DispatchQueue.main.async {
        Player.shared.download(urlStr: urlStr, filename: filename)
    }
}

private struct Snapshot: Decodable {
    let id, title, artist, album: String
    let cover: String?
    let isPlaying, isRadio: Bool
    let currentTime, duration: Double
}

private final class Player {
    static let shared = Player()
    weak var view: WKWebView?
    private let session = AVAudioSession.sharedInstance()
    private var playing = false
    private var resumeAfterInterruption = false
    private var artworkURL: URL?
    private var artworkTask: URLSessionDataTask?
    private var artworkCache = [URL: UIImage]()
    private var artworkCacheOrder = [URL]()
    private var info = [String: Any]()

    func install(_ view: WKWebView, _ send: @escaping SendCommand) {
        self.view = view
        let dark = UIColor(red: 10.0 / 255.0, green: 11.0 / 255.0, blue: 13.0 / 255.0, alpha: 1.0)
        view.isOpaque = false
        view.backgroundColor = dark
        view.scrollView.backgroundColor = dark
        view.scrollView.bouncesZoom = false
        view.scrollView.minimumZoomScale = 1.0
        view.scrollView.maximumZoomScale = 1.0
        view.scrollView.pinchGestureRecognizer?.isEnabled = false

        // Configure .playback category ONCE at launch so WKWebView inherits background audio
        // without the host process re-activating AVAudioSession mid-play and interrupting WebKit.GPU!
        configureCategoryOnce()

        func command(_ name: String, position: Double? = nil) -> MPRemoteCommandHandlerStatus {
            if (name == "resume" || name == "play" || name == "next" || name == "prev"),
               UIApplication.shared.applicationState != .active {
                activate()
            }
            var payload: [String: Any] = ["cmd": name]
            if let position = position { payload["position"] = position }
            guard let data = try? JSONSerialization.data(withJSONObject: payload),
                  let json = String(data: data, encoding: .utf8) else {
                return .commandFailed
            }
            if let webView = self.view {
                DispatchQueue.main.async {
                    webView.evaluateJavaScript(
                        "window.dispatchEvent(new CustomEvent('ruztune-media-cmd',{detail:\(json)}));",
                        completionHandler: nil
                    )
                }
                return .success
            }
            return json.withCString(send) == 1 ? .success : .commandFailed
        }

        let center = MPRemoteCommandCenter.shared()
        for (button, name) in [(center.playCommand, "resume"), (center.pauseCommand, "pause"),
                               (center.stopCommand, "pause"),
                               (center.togglePlayPauseCommand, "play"), (center.nextTrackCommand, "next"),
                               (center.previousTrackCommand, "prev")] {
            button.isEnabled = true
            button.addTarget { _ in command(name) }
        }
        center.changePlaybackPositionCommand.addTarget { event in
            guard let seek = event as? MPChangePlaybackPositionCommandEvent,
                  seek.positionTime.isFinite, seek.positionTime >= 0 else { return .commandFailed }
            return command("seek", position: seek.positionTime)
        }

        NotificationCenter.default.addObserver(forName: AVAudioSession.interruptionNotification,
                                               object: session, queue: .main) { [self] note in
            guard let type = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt else { return }
            if type == AVAudioSession.InterruptionType.began.rawValue {
                resumeAfterInterruption = playing
                if playing { _ = command("pause") }
            } else if type == AVAudioSession.InterruptionType.ended.rawValue {
                let options = note.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
                if resumeAfterInterruption && AVAudioSession.InterruptionOptions(rawValue: options).contains(.shouldResume) {
                    if activate() { _ = command("resume") }
                }
                resumeAfterInterruption = false
            }
        }
    }

    func download(urlStr: String, filename: String) {
        guard let url = URL(string: urlStr), url.host == "127.0.0.1" else {
            notifyDownload(ok: false, filename: filename, error: "Некорректная ссылка")
            return
        }
        let clean = filename
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: ":", with: "_")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let safeName = clean.isEmpty ? "RuzTune_Track.mp3" : (clean.lowercased().hasSuffix(".mp3") ? clean : "\(clean).mp3")

        URLSession.shared.downloadTask(with: url) { [weak self] tempURL, response, error in
            guard let self = self else { return }
            if let error = error {
                self.notifyDownload(ok: false, filename: safeName, error: error.localizedDescription)
                return
            }
            guard let tempURL = tempURL,
                  let http = response as? HTTPURLResponse,
                  (200...299).contains(http.statusCode) else {
                self.notifyDownload(ok: false, filename: safeName, error: "Ошибка загрузки файла")
                return
            }
            let dest = FileManager.default.temporaryDirectory.appendingPathComponent(safeName)
            try? FileManager.default.removeItem(at: dest)
            do {
                try FileManager.default.moveItem(at: tempURL, to: dest)
            } catch {
                self.notifyDownload(ok: false, filename: safeName, error: error.localizedDescription)
                return
            }
            DispatchQueue.main.async {
                guard let view = self.view,
                      let root = view.window?.rootViewController else {
                    self.notifyDownload(ok: true, filename: safeName, location: "Файлы")
                    return
                }
                let activity = UIActivityViewController(activityItems: [dest], applicationActivities: nil)
                if let pop = activity.popoverPresentationController {
                    pop.sourceView = view
                    pop.sourceRect = CGRect(x: view.bounds.midX, y: view.bounds.maxY - 60, width: 1, height: 1)
                }
                root.present(activity, animated: true)
                self.notifyDownload(ok: true, filename: safeName, location: "Сохраните в Файлы")
            }
        }.resume()
    }

    private func notifyDownload(ok: Bool, filename: String, location: String = "", error: String = "") {
        let payload: [String: Any] = ["ok": ok, "filename": filename, "location": location, "error": error]
        guard let data = try? JSONSerialization.data(withJSONObject: payload),
              let json = String(data: data, encoding: .utf8) else { return }
        DispatchQueue.main.async { [weak self] in
            self?.view?.evaluateJavaScript(
                "window.dispatchEvent(new CustomEvent('ruztune-download-done',{detail:\(json)}));",
                completionHandler: nil
            )
        }
    }

    private func configureCategoryOnce() {
        do {
            try session.setCategory(.playback, mode: .default)
        } catch {
            NSLog("RuzTune audio session category failed: %@", error.localizedDescription)
        }
    }

    @discardableResult
    private func activate() -> Bool {
        do {
            try session.setCategory(.playback, mode: .default)
            try session.setActive(true)
            return true
        } catch {
            NSLog("RuzTune audio session activation failed: %@", error.localizedDescription)
            return false
        }
    }

    func update(_ state: Snapshot) {
        playing = state.isPlaying
        let seekable = !state.isRadio && state.duration > 0
        MPRemoteCommandCenter.shared().changePlaybackPositionCommand.isEnabled = seekable
        info[MPMediaItemPropertyTitle] = state.title
        info[MPMediaItemPropertyArtist] = state.artist
        info[MPMediaItemPropertyAlbumTitle] = state.album
        info[MPMediaItemPropertyPlaybackDuration] = seekable ? state.duration : nil
        info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = state.currentTime
        info[MPNowPlayingInfoPropertyPlaybackRate] = playing ? 1.0 : 0.0
        info[MPNowPlayingInfoPropertyIsLiveStream] = state.isRadio
        updateArtwork(state.cover)
        MPNowPlayingInfoCenter.default().nowPlayingInfo = state.id.isEmpty ? nil : info
    }

    private func updateArtwork(_ cover: String?) {
        // Use the core's image proxy and its public-address checks.
        let trimmed = cover?.trimmingCharacters(in: .whitespacesAndNewlines)
        let raw = (trimmed?.isEmpty == false) ? trimmed : nil
        var url: URL? = nil
        if let raw = raw, var components = view?.url.flatMap({ URLComponents(url: $0, resolvingAgainstBaseURL: false) }) {
            components.fragment = nil
            if raw.hasPrefix("http://") || raw.hasPrefix("https://") {
                components.path = "/api/cover-proxy"
                components.queryItems = [URLQueryItem(name: "url", value: raw)]
                url = components.url
            } else if raw.hasPrefix("/") {
                components.path = raw
                components.queryItems = nil
                url = components.url
            }
        }
        guard url != artworkURL else { return }
        artworkURL = url
        artworkTask?.cancel()
        info[MPMediaItemPropertyArtwork] = nil
        guard let url = url else { return }
        if let cached = artworkCache[url] {
            info[MPMediaItemPropertyArtwork] = MPMediaItemArtwork(boundsSize: cached.size) { _ in cached }
            return
        }
        fetchArtwork(url, attempt: 0)
    }

    private func fetchArtwork(_ url: URL, attempt: Int) {
        artworkTask = URLSession.shared.dataTask(with: url) { [self] data, _, _ in
            if let data = data, let image = UIImage(data: data) {
                DispatchQueue.main.async { [self] in
                    self.artworkCache[url] = image
                    self.artworkCacheOrder.removeAll { $0 == url }
                    self.artworkCacheOrder.append(url)
                    if self.artworkCacheOrder.count > 12 {
                        let evicted = self.artworkCacheOrder.removeFirst()
                        self.artworkCache.removeValue(forKey: evicted)
                    }
                    guard url == self.artworkURL else { return }
                    self.info[MPMediaItemPropertyArtwork] = MPMediaItemArtwork(boundsSize: image.size) { _ in image }
                    MPNowPlayingInfoCenter.default().nowPlayingInfo = self.info
                }
                return
            }
            if attempt < 2 {
                DispatchQueue.main.asyncAfter(deadline: .now() + (attempt == 0 ? 0.45 : 1.0)) { [self] in
                    guard url == self.artworkURL else { return }
                    self.fetchArtwork(url, attempt: attempt + 1)
                }
            }
        }
        artworkTask?.resume()
    }
}
