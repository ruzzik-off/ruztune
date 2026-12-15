use super::*;
use tauri::{AppHandle, WebviewWindow};
use url::Url;
#[cfg(target_os = "windows")]
mod win_native {
    use super::*;
    use std::ffi::c_void;
    use std::time::{Duration, Instant};

    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(v_key: i32) -> i16;
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            dw_attribute: u32,
            pv_attribute: *const c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    /// Removes the Windows 11 1px rectangular DWM border from the transparent HUD window.
    pub fn strip_hud_border(window: &WebviewWindow) {
        if let Ok(hwnd) = window.hwnd() {
            let none_color: u32 = 0xFFFFFFFE; // DWMWA_COLOR_NONE
            let dwmwa_border_color: u32 = 34;
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd.0 as usize as *mut c_void,
                    dwmwa_border_color,
                    (&none_color as *const u32).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
    }

    /// Global Windows hotkey watcher: hold H + J continuously for 1 second to toggle HUD over any window.
    pub fn spawn_hj_watcher(bridge: Arc<Desktop>) {
        std::thread::spawn(move || {
            let mut hold_start: Option<Instant> = None;
            let mut triggered = false;
            loop {
                let h_down = unsafe { (GetAsyncKeyState(0x48) as u16 & 0x8000) != 0 };
                let j_down = unsafe { (GetAsyncKeyState(0x4A) as u16 & 0x8000) != 0 };
                if h_down && j_down {
                    let started = *hold_start.get_or_insert_with(Instant::now);
                    if !triggered && started.elapsed() >= Duration::from_millis(1000) {
                        triggered = true;
                        let b = bridge.clone();
                        let _ = bridge.app.run_on_main_thread(move || {
                            b.toggle_hud();
                        });
                    }
                } else {
                    hold_start = None;
                    triggered = false;
                }
                std::thread::sleep(Duration::from_millis(35));
            }
        });
    }
}

pub struct Desktop {
    app: AppHandle,
    #[cfg(target_os = "linux")]
    pub states: tokio::sync::watch::Sender<ruztune_core::PlayerState>,
    settings: std::sync::Mutex<serde_json::Value>,
}
const LOGIN: &str = "https://oauth.vk.com/authorize?client_id=6463690&display=page&redirect_uri=https://oauth.vk.com/blank.html&scope=audio,offline&response_type=token&revoke=1&v=5.131";
fn captured(url: &Url) -> Option<String> {
    if url.origin().ascii_serialization() != "https://oauth.vk.com" || url.path() != "/blank.html" {
        return None;
    }
    url::form_urlencoded::parse(url.fragment()?.as_bytes())
        .find(|(k, v)| k == "access_token" && !v.is_empty())
        .map(|(_, v)| v.into_owned())
}
fn dispatch(main: &WebviewWindow, name: &str, detail: serde_json::Value) {
    let _ = main.eval(format!(
        "window.dispatchEvent(new CustomEvent('ruztune-{name}',{{detail:{detail}}}))"
    ));
}
impl Desktop {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            #[cfg(target_os = "linux")]
            states: tokio::sync::watch::channel(Default::default()).0,
            settings: Default::default(),
        }
    }

    pub fn start_global_hotkeys(self: &Arc<Self>) {
        #[cfg(target_os = "windows")]
        win_native::spawn_hj_watcher(self.clone());
    }
    fn layout(&self, window: &WebviewWindow) -> tauri::Result<()> {
        let settings = self.settings.lock().unwrap().clone();
        let compact = settings["overlaySize"] == "compact";
        let size = if compact {
            tauri::LogicalSize::new(386., 64.)
        } else {
            tauri::LogicalSize::new(376., 184.)
        };
        window.set_size(size)?;
        // Wayland compositors own top-level placement.
        #[cfg(target_os = "linux")]
        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            && std::env::var("GDK_BACKEND").as_deref() != Ok("x11")
        {
            return Ok(());
        }
        if let Some(screen) = window.current_monitor()? {
            let pos = settings["overlayPos"].as_i64().unwrap_or(8).clamp(0, 8) as i32;
            let area = screen.work_area();
            let physical = size.to_physical::<u32>(screen.scale_factor());
            let x = area.size.width.saturating_sub(physical.width + 32) as i32;
            let y = area.size.height.saturating_sub(physical.height + 32) as i32;
            window.set_position(tauri::PhysicalPosition::new(
                area.position.x + 16 + x * (pos % 3) / 2,
                area.position.y + 16 + y * (pos / 3) / 2,
            ))?;
        }
        Ok(())
    }

    fn hud(&self, show: Option<bool>) -> tauri::Result<()> {
        let Some(main) = self.app.get_webview_window("main") else {
            return Ok(());
        };
        let existing = self.app.get_webview_window("hud");
        let visible = show.unwrap_or_else(|| {
            !existing
                .as_ref()
                .is_some_and(|w| w.is_visible().unwrap_or(false))
        });
        if visible {
            if let Some(w) = existing {
                self.layout(&w)?;
                w.show()?;
                w.eval("window.onHudShow?.()")?;
            } else {
                let url = main.url()?.join("/hud.html").unwrap();
                let hud =
                    WebviewWindowBuilder::new(&self.app, "hud", WebviewUrl::External(url.clone()))
                        .on_navigation(move |u| u.origin() == url.origin())
                        .initialization_script("window.__RUZTUNE_HUD_DRAG__ = true;")
                        .title("RuzTune HUD")
                        .decorations(false)
                        .transparent(true)
                        .shadow(false)
                        .always_on_top(true)
                        .skip_taskbar(true)
                        .inner_size(376., 184.)
                        .resizable(false)
                        .focused(false)
                        .build()?;
                #[cfg(target_os = "windows")]
                win_native::strip_hud_border(&hud);
                self.layout(&hud)?;
            }
        } else if let Some(w) = existing {
            w.eval("window.onHudHide?.()")?;
            w.hide()?;
        }
        dispatch(&main, "hud-visible", serde_json::json!({"visible":visible}));
        Ok(())
    }
}
impl PlatformBridge for Desktop {
    #[cfg(target_os = "linux")]
    fn on_player_sync(&self, state: ruztune_core::PlayerState) {
        self.states.send_replace(state);
    }
    fn on_settings(&self, settings: &serde_json::Value) {
        let previous = std::mem::replace(&mut *self.settings.lock().unwrap(), settings.clone());
        if previous["overlayPos"] == settings["overlayPos"]
            && previous["overlaySize"] == settings["overlaySize"]
        {
            return;
        }
        if let Some(hud) = self.app.get_webview_window("hud") {
            let _ = self.layout(&hud);
        }
    }
    fn toggle_fullscreen(&self) {
        if let Some(w) = self.app.get_webview_window("main") {
            if let Ok(v) = w.is_fullscreen() {
                let next = !v;
                #[cfg(target_os = "macos")]
                {
                    let _ = w.set_fullscreen(next);
                }
                #[cfg(not(target_os = "macos"))]
                {
                    if next {
                        let _ = w.set_decorations(false);
                        let _ = w.set_fullscreen(true);
                    } else {
                        let _ = w.set_fullscreen(false);
                        let _ = w.set_decorations(true);
                    }
                }
            }
        }
    }
    fn toggle_hud(&self) {
        let _ = self.hud(None);
    }
    fn show_hud(&self) {
        let _ = self.hud(Some(true));
    }
    fn drag_hud(&self) {
        if let Some(w) = self.app.get_webview_window("hud") {
            let _ = w.start_dragging();
        }
    }
    fn hide_hud(&self) {
        let _ = self.hud(Some(false));
    }
    fn open_external_url(&self, url: &str) -> bool {
        let Ok(parsed) = Url::parse(url) else {
            return false;
        };
        if parsed.scheme() != "https" {
            return false;
        }
        #[cfg(target_os = "windows")]
        let res = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
        #[cfg(target_os = "macos")]
        let res = std::process::Command::new("open").arg(url).spawn();
        #[cfg(target_os = "linux")]
        let res = std::process::Command::new("xdg-open").arg(url).spawn();
        res.is_ok()
    }
    fn clear_vk_session(&self) {
        if let Some(w) = self.app.get_webview_window("vk-login") {
            let _ = w.clear_all_browsing_data();
            let _ = w.destroy();
        }
    }
    fn open_vk_login(&self) {
        if let Some(w) = self.app.get_webview_window("vk-login") {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
            return;
        }
        let app = self.app.clone();
        let _ = WebviewWindowBuilder::new(
            &self.app,
            "vk-login",
            WebviewUrl::External(LOGIN.parse().unwrap()),
        )
        .incognito(true)
        .title("VK ID")
        .inner_size(510., 710.)
        .on_navigation(move |url| {
            if let Some(token) = captured(url) {
                if let Some(main) = app.get_webview_window("main") {
                    dispatch(&main, "vk-token", serde_json::json!({"token":token}));
                }
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(w) = handle.get_webview_window("vk-login") {
                        let _ = w.destroy();
                    }
                });
                return false;
            }
            url.scheme() == "https"
        })
        .build();
    }
}
#[test]
fn oauth_origin() {
    for (domain, valid) in [("oauth.vk.com", true), ("oauth.vk.com.example", false)] {
        let url = Url::parse(&format!(
            "https://{domain}/blank.html#access_token=a%2Bb&expires_in=0"
        ))
        .unwrap();
        assert_eq!(captured(&url).as_deref(), valid.then_some("a+b"))
    }
}
