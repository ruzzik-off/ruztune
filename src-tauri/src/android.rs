use jni::{
    objects::{JObject, JString, JValue},
    JNIEnv,
};
use ruztune_core::{PlatformBridge, PlayerCommand, PlayerState};
use std::sync::OnceLock;
use tauri::{async_runtime::Sender, AppHandle, Manager};

pub struct Android(pub AppHandle);

static COMMANDS: OnceLock<Sender<PlayerCommand>> = OnceLock::new();
static BASE_URL: OnceLock<url::Url> = OnceLock::new();

pub fn set_commands(sender: Sender<PlayerCommand>) {
    COMMANDS.set(sender).expect("one player server per process");
}

pub fn set_base_url(url: url::Url) {
    let _ = BASE_URL.set(url);
}

fn resolve_cover_url(cover: Option<&str>) -> String {
    let Some(raw) = cover.map(str::trim).filter(|s| !s.is_empty()) else {
        return String::new();
    };
    let Some(base) = BASE_URL.get() else {
        return String::new();
    };
    if raw.starts_with("http://") || raw.starts_with("https://") {
        if let Ok(mut u) = base.join("/api/cover-proxy") {
            u.query_pairs_mut().append_pair("url", raw);
            return u.to_string();
        }
    } else if raw.starts_with('/') {
        if let Ok(u) = base.join(raw) {
            return u.to_string();
        }
    }
    String::new()
}

impl Android {
    fn dispatch(&self, message: String) {
        if let Some(window) = self.0.get_webview_window("main") {
            let _ = window.with_webview(move |view| {
                view.jni_handle().exec(move |env, activity, _| {
                    let result = env.with_local_frame(4, |env| {
                        let text = env.new_string(message)?;
                        env.call_method(
                            activity,
                            "onPlayerMessage",
                            "(Ljava/lang/String;)V",
                            &[JValue::Object(&text)],
                        )?;
                        Ok::<_, jni::errors::Error>(())
                    });
                    if let Err(error) = result {
                        let _ = env.exception_clear();
                        eprintln!("Android player bridge: {error}");
                    }
                });
            });
        }
    }
}

impl PlatformBridge for Android {
    fn open_vk_login(&self) {
        self.dispatch("vk-login".into());
    }

    fn open_external_url(&self, url: &str) -> bool {
        self.dispatch(
            serde_json::json!({
                "type": "open-url",
                "url": url
            })
            .to_string(),
        );
        true
    }

    fn clear_vk_session(&self) {
        self.dispatch("vk-logout".into());
    }

    fn open_provider_login(&self, provider: &str, url: &str) {
        self.dispatch(
            serde_json::json!({
                "type": "provider-login",
                "provider": provider,
                "url": url
            })
            .to_string(),
        );
    }

    fn close_provider_login(&self, provider: &str) {
        self.dispatch(
            serde_json::json!({
                "type": "provider-login-close",
                "provider": provider
            })
            .to_string(),
        );
    }

    fn clear_provider_session(&self, provider: &str) {
        self.dispatch(
            serde_json::json!({
                "type": "provider-logout",
                "provider": provider
            })
            .to_string(),
        );
    }

    fn download_track(&self, path: &str, filename: &str) -> bool {
        let Some(base) = BASE_URL.get() else {
            return false;
        };
        let Ok(full) = base.join(path) else {
            return false;
        };
        self.dispatch(
            serde_json::json!({
                "type": "download",
                "url": full.to_string(),
                "filename": filename
            })
            .to_string(),
        );
        true
    }

    fn set_theme(&self, theme: &str) {
        self.dispatch(
            serde_json::json!({
                "type": "theme",
                "theme": theme
            })
            .to_string(),
        );
    }

    fn on_player_sync(&self, state: PlayerState) {
        let cover_url = resolve_cover_url(state.cover.as_deref());
        self.dispatch(
            serde_json::json!({
                "title": state.title, "artist": state.artist, "album": state.album,
                "cover": cover_url,
                "playing": state.is_playing, "radio": state.is_radio,
                "position": state.current_time, "duration": state.duration
            })
            .to_string(),
        );
    }
}

#[no_mangle]
pub extern "system" fn Java_app_ruztune_player_MediaPlaybackService_playerCommand(
    mut env: JNIEnv,
    _service: JObject,
    message: JString,
) {
    if let (Some(queue), Ok(raw)) = (COMMANDS.get(), env.get_string(&message)) {
        let json: String = raw.into();
        if let Ok(command) = serde_json::from_str(&json) {
            let _ = queue.try_send(command);
        }
    }
}
