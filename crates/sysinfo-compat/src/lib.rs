//! Minimal iOS-safe `sysinfo` 0.36 shim for `librespot-core`.
//! Upstream `sysinfo 0.36.x` fails to compile on `aarch64-apple-ios` because
//! `src/unix/apple/process.rs` calls macOS-only `libc::proc_pidinfo`.
//! `librespot-core` only queries `System::os_version()` and `System::kernel_version()`.

pub struct System;

impl System {
    pub fn os_version() -> Option<String> {
        #[cfg(target_os = "windows")]
        {
            Some("11".to_owned())
        }
        #[cfg(target_os = "macos")]
        {
            Some("15.0".to_owned())
        }
        #[cfg(target_os = "ios")]
        {
            Some("18.0".to_owned())
        }
        #[cfg(target_os = "android")]
        {
            Some("15".to_owned())
        }
        #[cfg(not(any(
            target_os = "windows",
            target_os = "macos",
            target_os = "ios",
            target_os = "android"
        )))]
        {
            Some("6.6".to_owned())
        }
    }

    pub fn kernel_version() -> Option<String> {
        #[cfg(target_os = "windows")]
        {
            Some("22631".to_owned())
        }
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        {
            Some("24.0.0".to_owned())
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "ios")))]
        {
            Some("6.6.0".to_owned())
        }
    }
}
