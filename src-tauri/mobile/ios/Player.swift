import UIKit
import AVFoundation
import CoreMedia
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
        guard let view = Player.shared.view,
              let root = view.window?.rootViewController else { return }
        let presentNew = {
            let vc = ProviderLogin(player: view, provider: provider, startUrl: url)
            let nav = UINavigationController(rootViewController: vc)
            nav.modalPresentationStyle = .pageSheet
            root.present(nav, animated: true)
        }
        if root.presentedViewController != nil {
            root.dismiss(animated: false, completion: presentNew)
        } else {
            presentNew()
        }
    }
}

@_cdecl("ruztune_close_provider_login")
public func closeProviderLogin(_ providerPtr: UnsafePointer<CChar>) {
    let provider = String(cString: providerPtr)
    DispatchQueue.main.async {
        guard let view = Player.shared.view,
              let root = view.window?.rootViewController,
              let nav = root.presentedViewController as? UINavigationController,
              let top = nav.viewControllers.first as? ProviderLogin,
              top.provider == provider else { return }
        nav.dismiss(animated: true)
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
                "music.youtube.com", "youtube.com", "accounts.google.com",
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

/// Native iOS AVPlayer + AVAudioSession + MPNowPlayingInfoCenter in ONE process.
/// Eliminates the WebKit.GPU vs. host-process audio-session conflict that paused `<audio>` after ~1s on iPhone.
private final class Player: NSObject, WKScriptMessageHandler {
    static let shared = Player()
    weak var view: WKWebView?

    private let session = AVAudioSession.sharedInstance()
    private let avPlayer = AVPlayer()
    private var timeObserver: Any?
    private var statusObservation: NSKeyValueObservation?
    private var rateObservation: NSKeyValueObservation?
    private var endObserver: NSObjectProtocol?
    private var activeSeq: Int = 0
    private var desiredPlaying = false
    private var desiredRate: Float = 1.0
    private var pendingSeekSec: Double = 0
    private var isRadioMode = false
    private var resumeAfterInterruption = false
    private var installedCommands = false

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

        // Attach native AVPlayer JS bridge (`window.webkit.messageHandlers.ruztuneAudio`)
        view.configuration.userContentController.removeScriptMessageHandler(forName: "ruztuneAudio")
        view.configuration.userContentController.add(self, name: "ruztuneAudio")

        avPlayer.automaticallyWaitsToMinimizeStalling = true
        avPlayer.actionAtItemEnd = .none

        configureCategoryOnce()

        if timeObserver == nil {
            let interval = CMTime(seconds: 0.25, preferredTimescale: 600)
            timeObserver = avPlayer.addPeriodicTimeObserver(forInterval: interval, queue: .main) { [weak self] time in
                guard let self = self, let item = self.avPlayer.currentItem else { return }
                let cur = time.seconds.isFinite && time.seconds >= 0 ? time.seconds : 0
                let rawDur = item.duration.seconds
                let dur = (rawDur.isFinite && rawDur > 0) ? rawDur : 0
                let isActuallyPlaying = self.avPlayer.timeControlStatus == .playing || self.desiredPlaying
                self.emitNativeAudio([
                    "type": "timeupdate",
                    "seq": self.activeSeq,
                    "currentTime": cur,
                    "duration": dur,
                    "playing": isActuallyPlaying
                ])
                if !self.isRadioMode {
                    self.info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = cur
                    if dur > 0 { self.info[MPMediaItemPropertyPlaybackDuration] = dur }
                    self.info[MPNowPlayingInfoPropertyPlaybackRate] = self.avPlayer.rate
                    if MPNowPlayingInfoCenter.default().nowPlayingInfo != nil {
                        MPNowPlayingInfoCenter.default().nowPlayingInfo = self.info
                    }
                }
            }
        }

        guard !installedCommands else { return }
        installedCommands = true

        func command(_ name: String, position: Double? = nil) -> MPRemoteCommandHandlerStatus {
            // Act directly on native AVPlayer for 0ms lockscreen/AirPods responsiveness even with screen off
            if name == "pause" {
                desiredPlaying = false
                avPlayer.pause()
            } else if name == "resume" {
                desiredPlaying = true
                activate()
                avPlayer.playImmediately(atRate: desiredRate)
            } else if name == "play" {
                if desiredPlaying || avPlayer.timeControlStatus == .playing {
                    desiredPlaying = false
                    avPlayer.pause()
                } else {
                    desiredPlaying = true
                    activate()
                    avPlayer.playImmediately(atRate: desiredRate)
                }
            } else if name == "seek", let pos = position {
                let target = CMTime(seconds: max(0, pos), preferredTimescale: 600)
                avPlayer.seek(to: target, toleranceBefore: .zero, toleranceAfter: .zero)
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
                resumeAfterInterruption = desiredPlaying
                if desiredPlaying { _ = command("pause") }
            } else if type == AVAudioSession.InterruptionType.ended.rawValue {
                let options = note.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
                if resumeAfterInterruption && AVAudioSession.InterruptionOptions(rawValue: options).contains(.shouldResume) {
                    if activate() { _ = command("resume") }
                }
                resumeAfterInterruption = false
            }
        }

        NotificationCenter.default.addObserver(forName: AVAudioSession.routeChangeNotification,
                                               object: session, queue: .main) { [self] note in
            guard let raw = note.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt,
                  let reason = AVAudioSession.RouteChangeReason(rawValue: raw),
                  reason == .oldDeviceUnavailable,
                  desiredPlaying else { return }
            _ = command("pause")
        }
    }

    // MARK: - WKScriptMessageHandler (`window.webkit.messageHandlers.ruztuneAudio`)

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        guard let body = message.body as? [String: Any],
              let action = body["action"] as? String else { return }
        switch action {
        case "load":
            let urlStr = body["url"] as? String ?? ""
            let seq = body["seq"] as? Int ?? (activeSeq + 1)
            let autoplay = (body["autoplay"] as? Bool) ?? (body["autoPlay"] as? Bool) ?? true
            let startAt = body["startAt"] as? Double ?? 0
            let volume = body["volume"] as? Double ?? Double(avPlayer.volume)
            let rate = body["rate"] as? Double ?? Double(desiredRate)
            let radio = body["isRadio"] as? Bool ?? false
            loadAndPlay(urlStr: urlStr, seq: seq, autoplay: autoplay, startAt: startAt,
                        volume: Float(volume), rate: Float(rate), isRadio: radio)
        case "play":
            desiredPlaying = true
            activate()
            avPlayer.playImmediately(atRate: isRadioMode ? 1.0 : desiredRate)
            emitNativeAudio(["type": "play", "seq": activeSeq])
        case "pause":
            desiredPlaying = false
            avPlayer.pause()
            emitNativeAudio(["type": "pause", "seq": activeSeq])
        case "seek":
            if let sec = (body["time"] as? Double) ?? (body["position"] as? Double), sec.isFinite, sec >= 0 {
                let cm = CMTime(seconds: sec, preferredTimescale: 600)
                avPlayer.seek(to: cm, toleranceBefore: .zero, toleranceAfter: .zero)
            }
        case "volume":
            if let v = (body["value"] as? Double) ?? (body["volume"] as? Double), v.isFinite {
                avPlayer.volume = Float(max(0.0, min(1.0, v)))
            }
        case "rate":
            if let r = (body["value"] as? Double) ?? (body["rate"] as? Double), r.isFinite, r > 0 {
                desiredRate = Float(max(0.5, min(2.0, r)))
                if desiredPlaying && !isRadioMode {
                    avPlayer.rate = desiredRate
                }
            }
        case "stop":
            desiredPlaying = false
            cleanupItemObservers()
            avPlayer.pause()
            avPlayer.replaceCurrentItem(with: nil)
        default:
            break
        }
    }

    private func resolveStreamUrl(_ raw: String) -> URL? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty { return nil }
        if trimmed.hasPrefix("http://") || trimmed.hasPrefix("https://") {
            return URL(string: trimmed)
        }
        if let base = view?.url {
            return URL(string: trimmed, relativeTo: base)?.absoluteURL
        }
        return URL(string: trimmed)
    }

    private func cleanupItemObservers() {
        statusObservation?.invalidate()
        statusObservation = nil
        rateObservation?.invalidate()
        rateObservation = nil
        if let obs = endObserver {
            NotificationCenter.default.removeObserver(obs)
            endObserver = nil
        }
    }

    private func loadAndPlay(urlStr: String, seq: Int, autoplay: Bool, startAt: Double,
                             volume: Float, rate: Float, isRadio: Bool) {
        activeSeq = seq
        isRadioMode = isRadio
        desiredRate = isRadio ? 1.0 : max(0.5, min(2.0, rate))
        desiredPlaying = autoplay
        pendingSeekSec = max(0, startAt)
        cleanupItemObservers()

        guard let fullUrl = resolveStreamUrl(urlStr) else {
            emitNativeAudio(["type": "error", "seq": seq, "message": "Некорректная ссылка аудио"])
            return
        }

        if autoplay {
            activate()
        }

        let asset = AVURLAsset(url: fullUrl)
        let item = AVPlayerItem(asset: asset)
        item.preferredForwardBufferDuration = isRadio ? 3.0 : 12.0

        statusObservation = item.observe(\.status, options: [.new]) { [weak self] obsItem, _ in
            DispatchQueue.main.async {
                guard let self = self, self.activeSeq == seq else { return }
                switch obsItem.status {
                case .readyToPlay:
                    let rawDur = obsItem.duration.seconds
                    let dur = (rawDur.isFinite && rawDur > 0) ? rawDur : 0
                    if self.pendingSeekSec > 0 && !self.isRadioMode {
                        let target = CMTime(seconds: self.pendingSeekSec, preferredTimescale: 600)
                        self.pendingSeekSec = 0
                        self.avPlayer.seek(to: target, toleranceBefore: .zero, toleranceAfter: .zero)
                    }
                    self.emitNativeAudio(["type": "loadedmetadata", "seq": seq, "duration": dur])
                    if self.desiredPlaying {
                        self.activate()
                        self.avPlayer.playImmediately(atRate: self.desiredRate)
                        self.emitNativeAudio(["type": "play", "seq": seq])
                    }
                case .failed:
                    let errMsg = obsItem.error?.localizedDescription ?? "Не удалось загрузить аудиопоток"
                    self.desiredPlaying = false
                    self.emitNativeAudio(["type": "error", "seq": seq, "message": errMsg])
                default:
                    break
                }
            }
        }

        endObserver = NotificationCenter.default.addObserver(
            forName: .AVPlayerItemDidPlayToEndTime,
            object: item,
            queue: .main
        ) { [weak self] _ in
            guard let self = self, self.activeSeq == seq else { return }
            self.emitNativeAudio(["type": "ended", "seq": seq])
        }

        avPlayer.volume = max(0.0, min(1.0, volume))
        avPlayer.replaceCurrentItem(with: item)
        if autoplay {
            avPlayer.playImmediately(atRate: desiredRate)
        }
    }

    private func emitNativeAudio(_ payload: [String: Any]) {
        guard let data = try? JSONSerialization.data(withJSONObject: payload),
              let json = String(data: data, encoding: .utf8),
              let webView = self.view else { return }
        DispatchQueue.main.async {
            webView.evaluateJavaScript(
                "window.dispatchEvent(new CustomEvent('ruztune-native-audio',{detail:\(json)}));",
                completionHandler: nil
            )
        }
    }

    // MARK: - Native Download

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

    // MARK: - AVAudioSession & Lock Screen Now Playing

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
        let seekable = !state.isRadio && state.duration > 0
        MPRemoteCommandCenter.shared().changePlaybackPositionCommand.isEnabled = seekable
        info[MPMediaItemPropertyTitle] = state.title
        info[MPMediaItemPropertyArtist] = state.artist
        info[MPMediaItemPropertyAlbumTitle] = state.album
        info[MPMediaItemPropertyPlaybackDuration] = seekable ? state.duration : nil
        info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = state.currentTime
        info[MPNowPlayingInfoPropertyPlaybackRate] = state.isPlaying ? Double(desiredRate) : 0.0
        info[MPNowPlayingInfoPropertyIsLiveStream] = state.isRadio
        updateArtwork(state.cover)
        MPNowPlayingInfoCenter.default().nowPlayingInfo = state.id.isEmpty ? nil : info
    }

    private func updateArtwork(_ cover: String?) {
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
