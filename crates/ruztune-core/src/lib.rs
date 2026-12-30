//! Loopback server shared by the desktop, mobile and headless players.
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    fs,
    sync::{mpsc, oneshot, Mutex},
};
use tower::ServiceExt;
use tower_http::services::ServeFile;
use url::Url;
mod artist;
mod library;
mod lyrics;
mod media;
mod providers;
mod radio;
mod shared;
mod vk;
mod vk_auth;

#[derive(Clone, Debug, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerState {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: Option<String>,
    pub is_playing: bool,
    pub is_radio: bool,
    pub current_time: f64,
    pub duration: f64,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum PlayerCommand {
    /// Legacy HUD toggle. Native play requests should send Resume.
    Play,
    Pause,
    Resume,
    Next,
    Prev,
    Seek {
        position: f64,
    },
    Shuffle,
    Repeat,
    ToggleVk,
    Dislike,
}

pub trait PlatformBridge: Send + Sync + 'static {
    fn open_vk_login(&self) {}
    fn open_provider_login(&self, _provider: &str, _url: &str) {
        let _ = self.open_external_url(_url);
    }
    fn close_provider_login(&self, _provider: &str) {}
    fn open_external_url(&self, _url: &str) -> bool {
        false
    }
    fn clear_vk_session(&self) {}
    fn clear_provider_session(&self, _provider: &str) {}
    fn download_track(&self, _url: &str, _filename: &str) -> bool {
        false
    }
    fn set_theme(&self, _theme: &str) {}
    fn toggle_fullscreen(&self) {}
    fn toggle_hud(&self) {}
    fn show_hud(&self) {}
    fn hide_hud(&self) {}
    fn drag_hud(&self) {}
    fn on_settings(&self, _settings: &Value) {}
    fn on_player_sync(&self, _state: PlayerState) {}
}

pub struct Headless;
impl PlatformBridge for Headless {}
pub struct CoreConfig {
    pub bind: SocketAddr,
    pub data_dir: PathBuf,
    pub app_dir: Option<PathBuf>,
    pub desktop: bool,
}

impl Default for CoreConfig {
    fn default() -> Self {
        Self {
            bind: ([127, 0, 0, 1], 0).into(),
            data_dir: "data".into(),
            app_dir: None,
            desktop: false,
        }
    }
}
/// Keep this handle alive. Send shutdown then await task for graceful exit.
pub struct RunningServer {
    pub addr: SocketAddr,
    pub shutdown: oneshot::Sender<()>,
    pub commands: mpsc::Sender<PlayerCommand>,
    pub task: tokio::task::JoinHandle<std::io::Result<()>>,
}

struct App {
    config: CoreConfig,
    bound_port: u16,
    bridge: Arc<dyn PlatformBridge>,
    state: Mutex<Value>,
    now: Mutex<PlayerState>,
    commands: mpsc::Sender<PlayerCommand>,
    queue: Mutex<mpsc::Receiver<PlayerCommand>>,
    client: reqwest::Client,
    vk_base: String,
    vk_lib_cache: Mutex<Option<(String, Instant, Vec<Value>)>>,
    vk_recs_cache: Mutex<Option<(String, Instant, Vec<Value>)>>,
    qr_auth: Mutex<Option<vk_auth::QrSession>>,
    ym_auth: Mutex<Option<providers::yandex::YandexDeviceSession>>,
    sp_auth: Mutex<Option<providers::spotify::SpotifyPkceSession>>,
    sp_session: Mutex<Option<librespot_core::Session>>,
}

type Shared = Arc<App>;
#[derive(Debug)]
struct Error(StatusCode, String);
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Self(StatusCode::BAD_GATEWAY, e.without_url().to_string())
    }
}

fn bad(msg: &str) -> Error {
    Error(StatusCode::BAD_REQUEST, msg.into())
}

type Api<T = Json<Value>> = Result<T, Error>;
fn ok() -> Json<Value> {
    Json(json!({"ok":true}))
}

impl App {
    async fn update(&self, change: impl FnOnce(&mut Value)) -> Api {
        let mut current = self.state.lock().await;
        let mut next = current.clone();
        change(&mut next);
        library::save(&self.config.data_dir, &next).await?;
        *current = next;
        Ok(ok())
    }
}

pub async fn start_server(
    config: CoreConfig,
    bridge: Arc<dyn PlatformBridge>,
) -> anyhow::Result<RunningServer> {
    serve(config, bridge, vk_auth::VK_API_BASE.into()).await
}

async fn serve(
    config: CoreConfig,
    bridge: Arc<dyn PlatformBridge>,
    vk_base: String,
) -> anyhow::Result<RunningServer> {
    let state = library::load(&config.data_dir).await?;
    bridge.on_settings(&state["settings"]);
    if let Some(theme) = state["settings"]["theme"].as_str() {
        bridge.set_theme(theme);
    }
    let listener = tokio::net::TcpListener::bind(config.bind).await?;
    let addr = listener.local_addr()?;
    let (shutdown, stop) = oneshot::channel();
    let (commands, rx) = mpsc::channel(64);
    let app = Arc::new(App {
        config,
        bound_port: addr.port(),
        vk_base,
        bridge,
        state: Mutex::new(state),
        now: Mutex::default(),
        commands: commands.clone(),
        queue: Mutex::new(rx),
        client: reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .pool_max_idle_per_host(16)
            .tcp_nodelay(true)
            .redirect(reqwest::redirect::Policy::none())
            .build()?,
        vk_lib_cache: Mutex::new(None),
        vk_recs_cache: Mutex::new(None),
        qr_auth: Mutex::new(None),
        ym_auth: Mutex::new(None),
        sp_auth: Mutex::new(None),
        sp_session: Mutex::new(None),
    });
    let router = Router::new()
        .route(
            "/api/health",
            get(|State(a): State<Shared>| async move {
                Json(json!({
                    "ok": true,
                    "app": "RuzTune",
                    "version": env!("CARGO_PKG_VERSION"),
                    "engine": "Rust",
                    "desktop": a.config.desktop
                }))
            }),
        )
        .route("/api/app/update-check", get(check_update))
        .route("/api/state", get(snapshot))
        .route("/api/state/settings", post(library::settings))
        .route("/api/state/playlists", post(library::playlists))
        .route("/api/state/favorites", post(library::favorite))
        .route("/api/state/dislikes/add", post(library::dislike_add))
        .route("/api/state/dislikes/remove", post(library::dislike_remove))
        .route(
            "/api/local/upload",
            post(library::upload).layer(DefaultBodyLimit::max(library::MAX)),
        )
        .route("/api/local/duration", post(library::duration))
        .route("/api/local/tracks/{id}", delete(library::remove))
        .route("/music/{filename}", get(library::music))
        .route("/api/download", get(media::download))
        .route("/api/download/save", post(media::save))
        .route("/api/mobile/download", post(media::mobile_download))
        .route("/api/shared/create", post(shared::create))
        .route("/api/shared/join", post(shared::join))
        .route("/api/shared/fetch", post(shared::fetch))
        .route("/api/shared/tracks/add", post(shared::add_track))
        .route("/api/shared/tracks/remove", post(shared::remove_track))
        .route("/api/vk/stream", get(media::stream))
        .route("/api/vk/prefetch", post(media::prefetch))
        .route("/api/media/prefetch", post(media::prefetch))
        .route("/api/radio/stream", get(media::stream))
        .route("/api/cover-proxy", get(media::stream))
        .route("/api/radio/stations", get(radio::stations))
        .route("/api/search/unified", post(providers::unified_search))
        .route("/api/sync/like", post(providers::sync_like))
        .route("/api/lyrics", post(lyrics::fetch))
        .route("/api/artist/page", post(artist::page))
        .route("/api/artist/release", post(artist::release_tracks))
        .route("/api/artist/avatars", post(artist::resolve_avatars))
        .route("/api/yandex/auth/start", post(providers::yandex::auth_start))
        .route("/api/yandex/auth/open", post(providers::yandex::auth_open_window))
        .route("/api/yandex/auth/poll", post(providers::yandex::auth_poll))
        .route("/api/yandex/auth/cancel", post(providers::yandex::auth_cancel))
        .route("/api/yandex/connect", post(providers::yandex::connect))
        .route("/api/yandex/disconnect", post(providers::yandex::disconnect))
        .route("/api/yandex/playlist_tracks", post(providers::yandex::playlist_tracks))
        .route("/api/yandex/audio/{action}", post(providers::yandex::modify_like))
        .route("/api/yandex/wave", post(providers::yandex::wave))
        .route("/api/yandex/stream", get(providers::yandex::stream))
        .route("/api/soundcloud/auth/login", post(providers::soundcloud::auth_login))
        .route("/api/soundcloud/connect", post(providers::soundcloud::connect))
        .route("/api/soundcloud/disconnect", post(providers::soundcloud::disconnect))
        .route("/api/soundcloud/playlist_tracks", post(providers::soundcloud::playlist_tracks))
        .route("/api/soundcloud/audio/{action}", post(providers::soundcloud::modify_like))
        .route("/api/soundcloud/charts", get(providers::soundcloud::charts))
        .route("/api/soundcloud/stream", get(providers::soundcloud::stream))
        .route("/api/spotify/auth/start", post(providers::spotify::auth_start))
        .route("/api/spotify/auth/poll", post(providers::spotify::auth_poll))
        .route("/api/spotify/auth/cancel", post(providers::spotify::auth_cancel))
        .route("/api/spotify/connect", post(providers::spotify::connect))
        .route("/api/spotify/disconnect", post(providers::spotify::disconnect))
        .route("/api/spotify/playlist_tracks", post(providers::spotify::playlist_tracks))
        .route("/api/spotify/audio/{action}", post(providers::spotify::modify_like))
        .route("/api/spotify/stream", get(providers::spotify_stream::stream))
        .route("/api/youtube/auth/login", post(providers::youtube::auth_login))
        .route("/api/youtube/connect", post(providers::youtube::connect))
        .route("/api/youtube/disconnect", post(providers::youtube::disconnect))
        .route("/api/youtube/playlist_tracks", post(providers::youtube::playlist_tracks))
        .route("/api/youtube/audio/{action}", post(providers::youtube::modify_like))
        .route("/api/youtube/stream", get(providers::youtube::stream))
        .route("/login", get(providers::spotify::auth_callback))
        .route("/api/vk/connect", post(vk::connect))
        .route("/api/vk/disconnect", post(vk::disconnect))
        .route("/api/vk/auth/qr/start", post(vk_auth::qr_start))
        .route("/api/vk/auth/qr/open", post(vk_auth::qr_open_window))
        .route("/api/vk/auth/qr/poll", post(vk_auth::qr_poll))
        .route("/api/vk/auth/qr/code", post(vk_auth::qr_submit_code))
        .route("/api/vk/auth/qr/cancel", post(vk_auth::qr_cancel))
        .route("/api/vk/auth/password", post(vk_auth::password_login))
        .route("/api/vk/open-url", post(vk_auth::open_url))
        .route("/api/vk/playlist_tracks", post(vk::playlist))
        .route("/api/vk/search", post(vk::search))
        .route("/api/vk/audio/{action}", post(vk::modify))
        .route("/api/vk/mixes", post(vk::mixes))
        .route("/api/vk/discover", post(vk::discover))
        .route("/api/mixes", post(vk::mixes))
        .route("/api/discover", post(vk::discover))
        .route("/api/mix/played", post(vk::played))
        .route("/api/player/state", get(player))
        .route("/api/player/sync", post(sync))
        .route("/api/player/cmd", post(command).get(receive))
        .route("/api/desktop/{*action}", post(desktop))
        .fallback(get(asset))
        .with_state(app)
        .layer(axum::middleware::from_fn(
            move |req: Request, next: axum::middleware::Next| async move {
                {
                    let hdr = |k| {
                        req.headers()
                            .get(k)
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                    };
                    let host = hdr(header::HOST);
                    let origin = hdr(header::ORIGIN);
                    let is_oauth_callback = req.method() == axum::http::Method::GET
                        && req.uri().path() == "/login";
                    let p = req.uri().path();
                    let is_media_get = matches!(
                        *req.method(),
                        axum::http::Method::GET | axum::http::Method::HEAD
                    ) && (p.starts_with("/music/")
                        || p == "/api/vk/stream"
                        || p == "/api/yandex/stream"
                        || p == "/api/soundcloud/stream"
                        || p == "/api/spotify/stream"
                        || p == "/api/youtube/stream"
                        || p == "/api/radio/stream"
                        || p == "/api/cover-proxy");
                    if (host != addr.to_string() && host != format!("localhost:{}", addr.port()))
                        || (!is_oauth_callback
                            && !is_media_get
                            && !origin.is_empty()
                            && origin != format!("http://{host}"))
                    {
                        return Error(StatusCode::FORBIDDEN, "Invalid origin".into())
                            .into_response();
                    }
                }
                let path = req.uri().path();
                let is_media_route = path.starts_with("/music/")
                    || path == "/api/vk/stream"
                    || path == "/api/yandex/stream"
                    || path == "/api/soundcloud/stream"
                    || path == "/api/spotify/stream"
                    || path == "/api/youtube/stream"
                    || path == "/api/radio/stream"
                    || path == "/api/cover-proxy";
                let is_static = matches!(
                    path.rsplit('.').next(),
                    Some("css" | "js" | "png" | "svg" | "webp" | "ico" | "woff2")
                );
                let mut res = next.run(req).await;
                if is_media_route {
                    res.headers_mut()
                        .entry(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                        .or_insert(axum::http::HeaderValue::from_static("*"));
                    res.headers_mut()
                        .entry(header::ACCESS_CONTROL_EXPOSE_HEADERS)
                        .or_insert(axum::http::HeaderValue::from_static(
                            "Content-Type, Content-Length, Content-Range, Accept-Ranges",
                        ));
                }
                if res.status().is_client_error()
                    && !res.headers().contains_key(header::CONTENT_RANGE)
                    && !res
                        .headers()
                        .get(header::CONTENT_TYPE)
                        .is_some_and(|v| v == "application/json")
                {
                    let code = res.status();
                    res = Error(code, code.to_string()).into_response();
                }
                let cache_val = if is_static {
                    "public, max-age=3600"
                } else {
                    "no-store"
                };
                res.headers_mut()
                    .entry(header::CACHE_CONTROL)
                    .or_insert(axum::http::HeaderValue::from_static(cache_val));
                res
            },
        ));
    let task = tokio::spawn(async move {
        axum::serve(listener, router)
            .with_graceful_shutdown(async {
                let _ = stop.await;
            })
            .await
    });
    Ok(RunningServer {
        addr,
        shutdown,
        commands,
        task,
    })
}

async fn snapshot(State(a): State<Shared>) -> Json<Value> {
    let root = &a.config.data_dir;
    Json(json!({
        "desktop": a.config.desktop,
        "commandQueue": true,
        "musicDir": root.join("music"),
        "downloadsDir": root.join("downloads"),
        "state": *a.state.lock().await
    }))
}

async fn sync(State(a): State<Shared>, Json(np): Json<PlayerState>) -> Json<Value> {
    *a.now.lock().await = np.clone();
    a.bridge.on_player_sync(np);
    ok()
}

async fn player(State(a): State<Shared>) -> Json<Value> {
    Json(json!({"nowPlaying":*a.now.lock().await,"settings":a.state.lock().await["settings"]}))
}

async fn command(State(a): State<Shared>, Json(cmd): Json<PlayerCommand>) -> Api {
    a.commands
        .try_send(cmd)
        .map_err(|_| Error(StatusCode::TOO_MANY_REQUESTS, "Queue full".into()))?;
    Ok(ok())
}

async fn receive(State(a): State<Shared>) -> Json<Option<PlayerCommand>> {
    Json(
        tokio::time::timeout(Duration::from_secs(15), async {
            a.queue.lock().await.recv().await
        })
        .await
        .ok()
        .flatten(),
    )
}

static UPDATE_CACHE: std::sync::OnceLock<std::sync::Mutex<Option<(Instant, Value)>>> =
    std::sync::OnceLock::new();

fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let maj = parts.next()?.parse::<u64>().ok()?;
    let min = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let pat = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((maj, min, pat))
}

fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

async fn check_update(State(a): State<Shared>) -> Json<Value> {
    let current = env!("CARGO_PKG_VERSION");
    let download_url = "https://ruzzik-off.github.io/ruztune/#download";
    if let Some(cache) = UPDATE_CACHE.get() {
        if let Ok(guard) = cache.lock() {
            if let Some((ts, cached)) = guard.as_ref() {
                if ts.elapsed() < Duration::from_secs(900) {
                    return Json(cached.clone());
                }
            }
        }
    }

    let mut latest_tag = String::new();
    let ua = format!("RuzTune/{current}");
    if let Ok(Ok(res)) = tokio::time::timeout(
        Duration::from_secs(5),
        a.client
            .get("https://ruzzik-off.github.io/ruztune/release.json")
            .header(header::USER_AGENT, &ua)
            .send(),
    )
    .await
    {
        if res.status().is_success() {
            if let Ok(v) = res.json::<Value>().await {
                if let Some(t) = v["tagName"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    latest_tag = t.to_owned();
                }
            }
        }
    }

    if latest_tag.is_empty() {
        if let Ok(Ok(res)) = tokio::time::timeout(
            Duration::from_secs(5),
            a.client
                .get("https://api.github.com/repos/ruzzik-off/ruztune/releases/latest")
                .header(header::USER_AGENT, &ua)
                .header(header::ACCEPT, "application/vnd.github+json")
                .send(),
        )
        .await
        {
            if res.status().is_success() {
                if let Ok(v) = res.json::<Value>().await {
                    if let Some(t) = v["tag_name"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                        latest_tag = t.to_owned();
                    }
                }
            }
        }
    }

    let latest_clean = latest_tag.trim_start_matches(['v', 'V']).to_owned();
    let available = !latest_clean.is_empty() && is_newer_version(current, &latest_clean);
    let payload = json!({
        "ok": true,
        "currentVersion": current,
        "latestVersion": if latest_clean.is_empty() { current } else { latest_clean.as_str() },
        "updateAvailable": available,
        "downloadUrl": download_url
    });

    if !latest_clean.is_empty() {
        let lock = UPDATE_CACHE.get_or_init(|| std::sync::Mutex::new(None));
        if let Ok(mut guard) = lock.lock() {
            *guard = Some((Instant::now(), payload.clone()));
        }
    }
    Json(payload)
}

async fn desktop(State(a): State<Shared>, Path(action): Path<String>) -> Api {
    match action.as_str() {
        "vk-login" => a.bridge.open_vk_login(),
        "fullscreen" => a.bridge.toggle_fullscreen(),
        "hud/toggle" => a.bridge.toggle_hud(),
        "hud/show" => a.bridge.show_hud(),
        "hud/hide" => a.bridge.hide_hud(),
        "hud/drag" => a.bridge.drag_hud(),
        _ => return Err(Error(StatusCode::NOT_FOUND, "Not found".into())),
    }
    Ok(Json(json!({"ok":true,"native":a.config.desktop})))
}

static ASSETS: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/../../app");
async fn asset(State(a): State<Shared>, req: Request) -> Response {
    let path = match req.uri().path() {
        "/" => "index.html",
        "/hud" => "hud.html",
        v => v.trim_start_matches('/'),
    };
    if path
        .split('/')
        .any(|p| p.starts_with('.') || p.contains(['\\', ':']))
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    if let Some(dir) = &a.config.app_dir {
        let file = dir.join(path);
        if file.is_file() {
            return ServeFile::new(file)
                .oneshot(req)
                .await
                .unwrap()
                .into_response();
        }
    }
    match ASSETS.get_file(path) {
        Some(f) => (
            [(
                header::CONTENT_TYPE,
                mime_guess::from_path(path)
                    .first_or_octet_stream()
                    .to_string(),
            )],
            f.contents(),
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod update_tests {
    use super::*;

    #[test]
    fn compares_semver_versions() {
        assert!(is_newer_version("0.2.3", "0.2.4"));
        assert!(is_newer_version("0.2.4", "v0.3.0"));
        assert!(is_newer_version("0.2.4", "1.0.0"));
        assert!(!is_newer_version("0.2.4", "0.2.4"));
        assert!(!is_newer_version("0.2.4", "0.2.3"));
        assert!(!is_newer_version("0.2.4", ""));
    }
}
