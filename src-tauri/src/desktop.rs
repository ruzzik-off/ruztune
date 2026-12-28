use super::*;
use tauri::{AppHandle, WebviewWindow};
use url::Url;

#[cfg(target_os = "windows")]
mod win_native {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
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

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    /// Opens an HTTPS URL in the default Windows browser via ShellExecuteW (preserves `&` query params unlike `cmd /C start`).
    pub fn open_url(url: &str) -> bool {
        let op: Vec<u16> = std::ffi::OsStr::new("open")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let file: Vec<u16> = std::ffi::OsStr::new(url)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let rc = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1, // SW_SHOWNORMAL
            )
        };
        rc > 32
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
    let origin = url.origin().ascii_serialization();
    if (origin != "https://oauth.vk.com" && origin != "https://oauth.vk.ru")
        || url.path() != "/blank.html"
    {
        return None;
    }
    url::form_urlencoded::parse(url.fragment()?.as_bytes())
        .find(|(k, v)| k == "access_token" && !v.is_empty())
        .map(|(_, v)| v.into_owned())
}

fn captured_yandex(url: &Url) -> Option<String> {
    if url.scheme() != "https" {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    if !matches!(
        host.as_str(),
        "music.yandex.ru" | "oauth.yandex.ru" | "music.yandex.com" | "oauth.yandex.com"
    ) {
        return None;
    }
    url::form_urlencoded::parse(url.fragment()?.as_bytes())
        .find(|(k, v)| k == "access_token" && !v.is_empty())
        .map(|(_, v)| v.into_owned())
}

fn is_spotify_loopback(url: &Url) -> bool {
    url.scheme() == "http"
        && matches!(url.host_str(), Some("127.0.0.1" | "localhost"))
        && url.path() == "/login"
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

    fn position_side_login(&self, win: &WebviewWindow) {
        #[cfg(target_os = "linux")]
        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            && std::env::var("GDK_BACKEND").as_deref() != Ok("x11")
        {
            return;
        }
        let Some(main) = self.app.get_webview_window("main") else {
            return;
        };
        let (Ok(Some(mon)), Ok(mpos), Ok(msize)) = (
            main.current_monitor(),
            main.outer_position(),
            main.outer_size(),
        ) else {
            return;
        };
        let area = mon.work_area();
        let w = (520.0 * mon.scale_factor()) as i32;
        let h = (720.0 * mon.scale_factor()) as i32;
        let right_edge = mpos.x + msize.width as i32;
        let area_right = area.position.x + area.size.width as i32;
        let x = if right_edge + w + 12 <= area_right {
            right_edge + 12
        } else {
            (area_right - w - 24).max(area.position.x + 24)
        };
        let y = (area.position.y + ((area.size.height as i32 - h).max(0) / 2))
            .max(area.position.y + 16);
        let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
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
        {
            return win_native::open_url(url);
        }
        #[cfg(target_os = "macos")]
        {
            return std::process::Command::new("open").arg(url).spawn().is_ok();
        }
        #[cfg(target_os = "linux")]
        {
            return std::process::Command::new("xdg-open").arg(url).spawn().is_ok();
        }
        #[allow(unreachable_code)]
        false
    }
    fn clear_vk_session(&self) {
        for lbl in ["vk-login", "provider-login-vk-qr"] {
            if let Some(w) = self.app.get_webview_window(lbl) {
                let _ = w.clear_all_browsing_data();
                let _ = w.destroy();
            }
        }
    }
    fn clear_provider_session(&self, provider: &str) {
        let label = format!("provider-login-{provider}");
        if let Some(w) = self.app.get_webview_window(&label) {
            let _ = w.clear_all_browsing_data();
            let _ = w.destroy();
        }
    }
    fn close_provider_login(&self, provider: &str) {
        let label = format!("provider-login-{provider}");
        let app = self.app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(350));
            if let Some(w) = app.get_webview_window(&label) {
                let _ = w.destroy();
            }
        });
    }
    fn open_provider_login(&self, provider: &str, url: &str) {
        let Ok(parsed) = Url::parse(url) else {
            return;
        };
        if parsed.scheme() != "https" {
            return;
        }
        let label = format!("provider-login-{provider}");
        // For Spotify / VK QR, always refresh the existing window with the fresh PKCE/QR URL!
        if let Some(w) = self.app.get_webview_window(&label) {
            if matches!(provider, "spotify" | "vk-qr") {
                let _ = w.navigate(parsed);
            }
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
            return;
        }
        let title = match provider {
            "vk-qr" => "Вход в VK ID",
            "yandex" => "Вход в Яндекс ID",
            "spotify" => "Вход в Spotify",
            "soundcloud" => "Вход в SoundCloud",
            "youtube" => "Вход в YouTube Music",
            _ => "Вход",
        };
        let app = self.app.clone();
        let prov = provider.to_owned();
        let lbl = label.clone();

        #[allow(unused_mut)]
        let mut builder =
            WebviewWindowBuilder::new(&self.app, &label, WebviewUrl::External(parsed))
                .incognito(true)
                .title(title)
                .inner_size(520., 720.)
                .on_navigation(move |nav_url| {
                    if prov == "yandex" {
                        if let Some(token) = captured_yandex(nav_url) {
                            if let Some(main) = app.get_webview_window("main") {
                                dispatch(
                                    &main,
                                    "provider-auth",
                                    serde_json::json!({"provider": "yandex", "token": token}),
                                );
                            }
                            let handle = app.clone();
                            let close_lbl = lbl.clone();
                            tauri::async_runtime::spawn(async move {
                                if let Some(w) = handle.get_webview_window(&close_lbl) {
                                    let _ = w.destroy();
                                }
                            });
                            return false;
                        }
                    }
                    if prov == "spotify" && is_spotify_loopback(nav_url) {
                        return true;
                    }
                    nav_url.scheme() == "https"
                });

        // Clean modern desktop browser UA for YouTube Music / Google Sign-In on non-Windows platforms
        #[cfg(not(target_os = "windows"))]
        if matches!(provider, "youtube" | "spotify") {
            builder = builder.user_agent(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36",
            );
        }

        let Ok(win) = builder.build() else {
            return;
        };
        self.position_side_login(&win);

        if provider == "soundcloud" {
            // Read cookies from a dedicated thread (never inside on_navigation) to avoid WebView2 deadlock.
            let poll_app = self.app.clone();
            let poll_lbl = label;
            std::thread::spawn(move || {
                let urls = [
                    Url::parse("https://soundcloud.com").unwrap(),
                    Url::parse("https://secure.soundcloud.com").unwrap(),
                    Url::parse("https://m.soundcloud.com").unwrap(),
                ];
                for _ in 0..720 {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    let Some(win) = poll_app.get_webview_window(&poll_lbl) else {
                        break;
                    };
                    let mut found_tok: Option<String> = None;
                    if let Ok(Ok(all_cookies)) =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| win.cookies()))
                    {
                        found_tok = all_cookies
                            .into_iter()
                            .find(|c| c.name() == "oauth_token" && !c.value().trim().is_empty())
                            .map(|c| c.value().trim().to_owned());
                    }
                    if found_tok.is_none() {
                        for u in &urls {
                            if let Ok(Ok(cookies)) = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| win.cookies_for_url(u.clone())),
                            ) {
                                if let Some(tok) = cookies
                                    .into_iter()
                                    .find(|c| {
                                        c.name() == "oauth_token" && !c.value().trim().is_empty()
                                    })
                                    .map(|c| c.value().trim().to_owned())
                                {
                                    found_tok = Some(tok);
                                    break;
                                }
                            }
                        }
                    }
                    if let Some(tok) = found_tok {
                        if let Some(main) = poll_app.get_webview_window("main") {
                            dispatch(
                                &main,
                                "provider-auth",
                                serde_json::json!({"provider": "soundcloud", "token": tok}),
                            );
                        }
                        let _ = win.destroy();
                        break;
                    }
                }
            });
        } else if provider == "youtube" {
            let poll_app = self.app.clone();
            let poll_lbl = label;
            std::thread::spawn(move || {
                let ytm_url = Url::parse("https://music.youtube.com/").unwrap();
                for _ in 0..900 {
                    std::thread::sleep(std::time::Duration::from_millis(600));
                    let Some(win) = poll_app.get_webview_window(&poll_lbl) else {
                        break;
                    };
                    let on_ytm = win
                        .url()
                        .ok()
                        .and_then(|u| u.host_str().map(|h| h.eq_ignore_ascii_case("music.youtube.com")))
                        .unwrap_or(false);
                    if !on_ytm {
                        continue;
                    }
                    let cookies = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        win.cookies_for_url(ytm_url.clone())
                    }))
                    .ok()
                    .and_then(Result::ok)
                    .or_else(|| {
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| win.cookies()))
                            .ok()
                            .and_then(Result::ok)
                    })
                    .unwrap_or_default();

                    let mut map = std::collections::BTreeMap::<String, String>::new();
                    for c in cookies {
                        let dom = c.domain().unwrap_or("");
                        if dom.is_empty() || dom.ends_with("youtube.com") {
                            if !c.value().trim().is_empty() {
                                map.insert(c.name().to_owned(), c.value().to_owned());
                            }
                        }
                    }
                    let sapisid = map
                        .get("__Secure-3PAPISID")
                        .or_else(|| map.get("SAPISID"))
                        .or_else(|| map.get("__Secure-1PAPISID"))
                        .cloned();
                    let has_sid = map.contains_key("__Secure-3PSID") || map.contains_key("SID");
                    if let (Some(sap), true) = (sapisid, has_sid) {
                        let cookie_hdr = map
                            .into_iter()
                            .map(|(k, v)| format!("{k}={v}"))
                            .collect::<Vec<_>>()
                            .join("; ");
                        if let Some(main) = poll_app.get_webview_window("main") {
                            dispatch(
                                &main,
                                "provider-auth",
                                serde_json::json!({
                                    "provider": "youtube",
                                    "token": sap,
                                    "cookie": cookie_hdr
                                }),
                            );
                        }
                        let _ = win.destroy();
                        break;
                    }
                }
            });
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
        if let Ok(win) = WebviewWindowBuilder::new(
            &self.app,
            "vk-login",
            WebviewUrl::External(LOGIN.parse().unwrap()),
        )
        .incognito(true)
        .title("VK ID")
        .inner_size(520., 720.)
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
        .build()
        {
            self.position_side_login(&win);
        }
    }
}

#[test]
fn oauth_origin() {
    for (domain, valid) in [
        ("oauth.vk.com", true),
        ("oauth.vk.ru", true),
        ("oauth.vk.com.example", false),
    ] {
        let url = Url::parse(&format!(
            "https://{domain}/blank.html#access_token=a%2Bb&expires_in=0"
        ))
        .unwrap();
        assert_eq!(captured(&url).as_deref(), valid.then_some("a+b"))
    }
}
