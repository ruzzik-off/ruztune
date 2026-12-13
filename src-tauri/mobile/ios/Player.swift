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
    private var info = [String: Any]()

    func install(_ view: WKWebView, _ send: @escaping SendCommand) {
        self.view = view
        activate()

        func command(_ name: String, position: Double? = nil) -> MPRemoteCommandHandlerStatus {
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

    @discardableResult
    private func activate() -> Bool {
        do {
            try session.setCategory(.playback)
            try session.setActive(true)
            return true
        } catch {
            NSLog("RuzTune audio session activation failed: %@", error.localizedDescription)
            return false
        }
    }

    func update(_ state: Snapshot) {
        if state.isPlaying && !playing { activate() }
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
        artworkTask = URLSession.shared.dataTask(with: url) { [self] data, _, _ in
            guard let data = data, let image = UIImage(data: data) else { return }
            DispatchQueue.main.async { [self] in
                guard url == self.artworkURL else { return }
                self.info[MPMediaItemPropertyArtwork] = MPMediaItemArtwork(boundsSize: image.size) { _ in image }
                MPNowPlayingInfoCenter.default().nowPlayingInfo = self.info
            }
        }
        artworkTask?.resume()
    }
}
