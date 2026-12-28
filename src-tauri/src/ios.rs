use ruztune_core::{PlatformBridge, PlayerCommand, PlayerState};
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::OnceLock;
use tauri::{async_runtime::Sender, WebviewWindow};

pub struct Ios;

static COMMANDS: OnceLock<Sender<PlayerCommand>> = OnceLock::new();
static BASE_URL: OnceLock<url::Url> = OnceLock::new();

extern "C" {
    fn ruztune_install(view: *mut c_void, send: extern "C" fn(*const c_char) -> i32);
    fn ruztune_sync(json: *const c_char);
    fn ruztune_login();
    fn ruztune_open_url(url: *const c_char);
    fn ruztune_clear_vk();
    fn ruztune_provider_login(provider: *const c_char, url: *const c_char);
    fn ruztune_close_provider_login(provider: *const c_char);
    fn ruztune_clear_provider(provider: *const c_char);
    fn ruztune_download(url: *const c_char, filename: *const c_char);
}

pub fn set_commands(commands: Sender<PlayerCommand>) {
    COMMANDS
        .set(commands)
        .expect("iOS player already installed");
}

pub fn set_base_url(url: url::Url) {
    let _ = BASE_URL.set(url);
}

extern "C" fn send(json: *const c_char) -> i32 {
    // Swift passes a borrowed NUL-terminated string for this call only.
    let bytes = unsafe { CStr::from_ptr(json) }.to_bytes();
    let Ok(command) = serde_json::from_slice::<PlayerCommand>(bytes) else {
        return 0;
    };
    COMMANDS
        .get()
        .is_some_and(|tx| tx.try_send(command).is_ok()) as i32
}

pub fn install(window: &WebviewWindow) -> tauri::Result<()> {
    // Wry configures inline playback and autoplay before constructing WKWebView.
    // with_webview runs on the UI thread. Swift keeps only a weak reference.
    window.with_webview(|view| unsafe { ruztune_install(view.inner(), send) })
}

impl PlatformBridge for Ios {
    fn on_player_sync(&self, state: PlayerState) {
        if let Ok(bytes) = serde_json::to_vec(&state) {
            if let Ok(json) = CString::new(bytes) {
                // Swift copies the bytes before dispatching onto the main queue.
                unsafe { ruztune_sync(json.as_ptr()) }
            }
        }
    }

    fn open_vk_login(&self) {
        unsafe { ruztune_login() }
    }

    fn open_external_url(&self, url: &str) -> bool {
        let Ok(c_url) = CString::new(url) else {
            return false;
        };
        unsafe { ruztune_open_url(c_url.as_ptr()) }
        true
    }

    fn clear_vk_session(&self) {
        unsafe { ruztune_clear_vk() }
    }

    fn open_provider_login(&self, provider: &str, url: &str) {
        let (Ok(p), Ok(u)) = (CString::new(provider), CString::new(url)) else {
            return;
        };
        unsafe { ruztune_provider_login(p.as_ptr(), u.as_ptr()) }
    }

    fn close_provider_login(&self, provider: &str) {
        let Ok(p) = CString::new(provider) else {
            return;
        };
        unsafe { ruztune_close_provider_login(p.as_ptr()) }
    }

    fn clear_provider_session(&self, provider: &str) {
        let Ok(p) = CString::new(provider) else {
            return;
        };
        unsafe { ruztune_clear_provider(p.as_ptr()) }
    }

    fn download_track(&self, path: &str, filename: &str) -> bool {
        let Some(base) = BASE_URL.get() else {
            return false;
        };
        let Ok(full) = base.join(path) else {
            return false;
        };
        let (Ok(u), Ok(n)) = (CString::new(full.to_string()), CString::new(filename)) else {
            return false;
        };
        unsafe { ruztune_download(u.as_ptr(), n.as_ptr()) }
        true
    }
}
