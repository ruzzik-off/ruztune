use reqwest::{header, Client, StatusCode};
use ruztune_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Bridge(Mutex<Vec<String>>);
impl Bridge {
    fn push(&self, s: &str) {
        self.0.lock().unwrap().push(s.to_owned())
    }
}
impl PlatformBridge for Bridge {
    fn on_player_sync(&self, state: PlayerState) {
        self.push(&state.title)
    }
    fn toggle_fullscreen(&self) {
        self.push("fullscreen")
    }
    fn toggle_hud(&self) {
        self.push("toggle")
    }
    fn show_hud(&self) {
        self.push("show")
    }
    fn hide_hud(&self) {
        self.push("hide")
    }
    fn open_vk_login(&self) {
        self.push("vk-login")
    }
    fn open_provider_login(&self, provider: &str, _url: &str) {
        self.push(&format!("provider-login:{provider}"))
    }
}
struct Fixture {
    dir: tempfile::TempDir,
    bridge: Arc<Bridge>,
    server: RunningServer,
    client: Client,
}
impl Fixture {
    async fn new() -> Self {
        let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let bridge = Arc::new(Bridge::default());
        let server = start_server(
            CoreConfig {
                data_dir: dir.path().into(),
                ..Default::default()
            },
            bridge.clone(),
        )
        .await
        .unwrap();
        Self {
            dir,
            bridge,
            server,
            client: Client::new(),
        }
    }
    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.server.addr)
    }
    async fn get(&self, path: &str) -> Value {
        self.client
            .get(self.url(path))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap()
    }
    async fn post(&self, path: &str, body: Value) -> Value {
        self.client
            .post(self.url(path))
            .json(&body)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap()
    }
    async fn upload(&self) -> Value {
        let r = self
            .client
            .post(self.url("/api/local/upload"))
            .header("X-File-Name", "A%20-%20%D0%AF.mp3")
            .header("X-Duration", "42")
            .body("0123456789")
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .await
            .unwrap();
        r["track"].clone()
    }
}
#[tokio::test]
async fn embedded_smoke_and_origin() {
    let f = Fixture::new().await;
    assert_eq!(f.get("/api/health").await["engine"], "Rust");
    let s = f.get("/api/state").await;
    assert_eq!(s["desktop"], false);
    assert_eq!(s["state"]["likedIds"], json!([]));
    let r = f.get("/api/radio/stations").await;
    assert_eq!(r["stations"].as_array().unwrap().len(), 12);
    assert_eq!(r["stations"][0]["id"], "radio_record");
    assert_eq!(r["stations"][11]["id"], "radio_jazz");
    for (path, fragment) in [
        ("/", "viewport-fit=cover"),
        ("/hud", "hudStage"),
        ("/hud.html", "/api/player/state"),
        ("/js/app.js", "ruztune-media-cmd"),
        ("/css/styles.css", "safe-area-inset-top"),
    ] {
        let res = f.client.get(f.url(path)).send().await.unwrap();
        assert!(res.text().await.unwrap().contains(fragment), "{path}");
    }
    for (key, v) in [("Origin", "https://example.org"), ("Host", "example.org")] {
        assert_eq!(
            f.client
                .get(f.url("/api/state"))
                .header(key, v)
                .send()
                .await
                .unwrap()
                .status(),
            403
        );
    }
    assert_eq!(
        f.client
            .get(f.url("/data/state.json"))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
}
#[tokio::test]
async fn settings_survive_shutdown_and_dev_override() {
    let f = Fixture::new().await;
    let settings = json!({"theme":"light","volume":0.5});
    f.post("/api/state/settings", json!({"settings":settings}))
        .await;
    f.server.shutdown.send(()).unwrap();
    f.server.task.await.unwrap().unwrap();
    let app = f.dir.path().join("app");
    std::fs::create_dir(&app).unwrap();
    std::fs::write(app.join("index.html"), "override").unwrap();
    std::fs::write(f.dir.path().join("music/import.flac"), "music").unwrap();
    let server = start_server(
        CoreConfig {
            data_dir: f.dir.path().into(),
            app_dir: Some(app),
            ..Default::default()
        },
        Arc::new(Headless),
    )
    .await
    .unwrap();
    let f = Fixture { server, ..f };
    let saved = f.get("/api/state").await;
    assert_eq!(saved["state"]["settings"], settings);
    assert_eq!(saved["state"]["localTracks"][0]["filename"], "import.flac");
    assert_eq!(
        f.client
            .get(f.url("/"))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap(),
        "override"
    );
}
#[tokio::test]
async fn local_range_and_download() {
    let f = Fixture::new().await;
    let t = f.upload().await;
    assert_eq!(t["title"], "Я");
    assert_eq!(t["artist"], "A");
    assert_eq!(t["duration"], 42);
    let url = t["url"].as_str().unwrap();
    for (range, body) in [
        ("bytes=3-6", "3456"),
        ("bytes=-3", "789"),
        ("bytes=7-", "789"),
    ] {
        let r = f
            .client
            .get(f.url(url))
            .header("range", range)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 206);
        assert_eq!(r.headers()["accept-ranges"], "bytes");
        assert_eq!(r.text().await.unwrap(), body);
    }
    let r = f
        .client
        .get(f.url(url))
        .header("range", "bytes=11-")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 416);
    let r = f
        .client
        .get(f.url("/api/download"))
        .query(&[("url", url), ("name", "Тест.mp3")])
        .send()
        .await
        .unwrap();
    assert!(r.headers()["content-disposition"]
        .to_str()
        .unwrap()
        .contains("UTF-8''"));
    assert_eq!(r.text().await.unwrap(), "0123456789");
    let saved = f
        .post(
            "/api/download/save",
            json!({"url":url,"name":"../test.mp3","addToLibrary":true}),
        )
        .await;
    assert!(!saved["filename"].as_str().unwrap().contains('/'));
    assert_eq!(saved["track"]["source"], "local");
    assert_eq!(
        std::fs::read(
            f.dir
                .path()
                .join("downloads")
                .join(saved["filename"].as_str().unwrap())
        )
        .unwrap(),
        b"0123456789"
    );
}
#[tokio::test]
async fn favorites_playlists_duration_mixes_and_cleanup() {
    let f = Fixture::new().await;
    let t = f.upload().await;
    let id = t["id"].as_str().unwrap();
    for _ in 0..2 {
        f.post(
            "/api/state/favorites",
            json!({"trackId":id,"liked":true,"trackMeta":t}),
        )
        .await;
    }
    f.post(
        "/api/state/playlists",
        json!({"customPlaylists":[{"id":"p","title":"P","trackIds":[id]}]}),
    )
    .await;
    f.post("/api/local/duration", json!({"trackId":id,"duration":50}))
        .await;
    let s = f.get("/api/state").await;
    assert_eq!(s["state"]["likedIds"], json!([id]));
    assert_eq!(s["state"]["likedTracksCache"][id], t);
    assert_eq!(s["state"]["localTracks"][0]["duration"], 50);
    let m = f.post("/api/vk/mixes", json!({"token":""})).await;
    assert_eq!(m["mixes"]["hero"]["trackCount"], 1);
    f.post("/api/mix/played", json!({"trackId":id})).await;
    let m = f.post("/api/vk/mixes", json!({"forceRefresh":true})).await;
    assert_eq!(m["mixes"]["hero"]["trackCount"], 0);
    let r = f
        .client
        .delete(f.url(&format!("/api/local/tracks/{id}")))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let s = f.get("/api/state").await;
    assert_eq!(s["state"]["likedIds"], json!([]));
    assert_eq!(s["state"]["localTracks"], json!([]));
    assert_eq!(s["state"]["customPlaylists"][0]["trackIds"], json!([]));
    assert_eq!(
        f.client
            .get(f.url(t["url"].as_str().unwrap()))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
}
#[tokio::test]
async fn bridge_and_fifo() {
    let f = Fixture::new().await;
    f.post(
        "/api/player/sync",
        json!({"title":"One","isPlaying":true,"currentTime":1.5,"repeat":"one"}),
    )
    .await;
    let p = f.get("/api/player/state").await;
    assert_eq!(p["nowPlaying"]["repeat"], "one");
    assert_eq!(p["nowPlaying"]["currentTime"], 1.5);
    for path in [
        "vk-login",
        "fullscreen",
        "hud/toggle",
        "hud/show",
        "hud/hide",
    ] {
        f.post(&format!("/api/desktop/{path}"), json!({})).await;
    }
    assert_eq!(
        *f.bridge.0.lock().unwrap(),
        ["One", "vk-login", "fullscreen", "toggle", "show", "hide"]
    );
    for cmd in [
        "play",
        "shuffle",
        "repeat",
        "next",
        "prev",
        "toggle_vk",
        "pause",
        "resume",
    ] {
        f.post("/api/player/cmd", json!({"cmd":cmd})).await;
    }
    f.server
        .commands
        .send(PlayerCommand::Seek { position: 12.5 })
        .await
        .unwrap();
    for cmd in [
        "play",
        "shuffle",
        "repeat",
        "next",
        "prev",
        "toggle_vk",
        "pause",
        "resume",
        "seek",
    ] {
        let data = f.get("/api/player/cmd").await;
        assert_eq!(data["cmd"], cmd);
        if cmd == "seek" {
            assert_eq!(data["position"], 12.5)
        }
    }
}
#[tokio::test]
async fn rejects_invalid_inputs() {
    let f = Fixture::new().await;
    for (path, req) in [
        ("/api/player/cmd", json!({"cmd":"invalid"})),
        ("/api/vk/connect", json!({"token":""})),
        ("/api/vk/search", json!({"token":"","q":"x"})),
        (
            "/api/vk/playlist_tracks",
            json!({"token":"","ownerId":1,"playlistId":1}),
        ),
        (
            "/api/vk/audio/add",
            json!({"token":"","ownerId":1,"audioId":2}),
        ),
        (
            "/api/vk/audio/delete",
            json!({"token":"","ownerId":1,"audioId":2}),
        ),
        ("/api/download/save", json!({"url":"/music/../state.json"})),
        ("/api/state/settings", json!({})),
        ("/api/state/playlists", json!({"customPlaylists":{}})),
    ] {
        let r = f.client.post(f.url(path)).json(&req).send().await.unwrap();
        assert!(r.status().is_client_error(), "{path}");
        assert!(r.json::<Value>().await.unwrap()["error"].is_string())
    }
    for path in [
        "/api/vk/stream",
        "/api/radio/stream",
        "/api/cover-proxy",
        "/api/download",
    ] {
        let r = f
            .client
            .get(f.url(path))
            .query(&[("url", "http://127.0.0.1/private")])
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::BAD_REQUEST)
    }
    let r = f
        .client
        .post(f.url("/api/local/upload"))
        .header("X-File-Name", "..%2Fstate.mp3")
        .body("x")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 400);
    assert_eq!(f.post("/api/vk/disconnect", json!({})).await["ok"], true);
}

#[tokio::test]
async fn multi_source_endpoints_and_oauth_loopback() {
    let f = Fixture::new().await;
    let s = f.get("/api/state").await;
    assert!(s["state"]["providers"].is_object());

    // Empty unified search and sync-like with zero connected providers succeed cleanly
    let search = f
        .post("/api/search/unified", json!({"q": "   ", "sources": ["vk", "yandex", "soundcloud", "spotify"]}))
        .await;
    assert_eq!(search["tracks"], json!([]));

    let synced = f
        .post(
            "/api/sync/like",
            json!({"track": {"source": "vk", "artist": "M83", "title": "Midnight City"}, "liked": true}),
        )
        .await;
    assert_eq!(synced["ok"], true);
    assert_eq!(synced["synced"], json!([]));

    // Spotify PKCE start invokes native bridge and loopback /login accepts Origin: null
    let sp_start = f.post("/api/spotify/auth/start", json!({})).await;
    assert_eq!(sp_start["ok"], true);
    let auth_url = sp_start["authUrl"].as_str().unwrap();
    assert!(auth_url.starts_with("https://accounts.spotify.com/authorize?"));
    assert!(auth_url.contains("code_challenge_method=S256"));
    assert!(f
        .bridge
        .0
        .lock()
        .unwrap()
        .iter()
        .any(|e| e == "provider-login:spotify"));

    let cb = f
        .client
        .get(f.url("/login"))
        .query(&[("error", "access_denied")])
        .header("Origin", "null")
        .send()
        .await
        .unwrap();
    assert_eq!(cb.status(), StatusCode::OK);
    assert!(cb.text().await.unwrap().contains("Spotify"));

    assert_eq!(f.post("/api/spotify/auth/cancel", json!({})).await["ok"], true);
    assert_eq!(f.post("/api/spotify/auth/poll", json!({})).await["status"], "idle");
    assert_eq!(f.post("/api/yandex/auth/cancel", json!({})).await["ok"], true);
    assert_eq!(f.post("/api/yandex/disconnect", json!({})).await["ok"], true);
    assert_eq!(f.post("/api/soundcloud/disconnect", json!({})).await["ok"], true);
    assert_eq!(f.post("/api/spotify/disconnect", json!({})).await["ok"], true);

    // Multi-source alias & embedded service logos
    let m = f.post("/api/mixes", json!({})).await;
    assert!(m["mixes"]["hero"].is_object());
    assert!(m["mixes"]["activeSources"].is_array());
    for logo in [
        "vk",
        "yandex",
        "soundcloud",
        "spotify",
        "vk-mask",
        "yandex-mask",
        "soundcloud-mask",
        "spotify-mask",
    ] {
        let resp = f
            .client
            .get(f.url(&format!("/assets/providers/{logo}.png")))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "Missing provider logo {logo}");
        assert_eq!(
            resp.headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("image/png")
        );
        let bytes = resp.bytes().await.unwrap();
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']), "Invalid PNG {logo}");
    }
}
