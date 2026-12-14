#[cfg(not(mobile))]
use ruztune_core::PlatformBridge;
use ruztune_core::{start_server, CoreConfig};
use std::{path::PathBuf, sync::Arc};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

#[cfg(target_os = "android")]
mod android;
#[cfg(not(mobile))]
mod desktop;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(target_os = "linux")]
mod linux_mpris;
#[cfg(not(mobile))]
mod tray;

fn data_dir(app: &tauri::App) -> tauri::Result<PathBuf> {
    #[cfg(not(mobile))]
    if std::path::Path::new("data").is_dir() {
        return Ok(std::env::current_dir()?.join("data"));
    }
    app.path().app_data_dir()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(not(mobile))]
    if std::env::args().any(|a| a == "--headless") || std::env::var_os("RUZTUNE_HEADLESS").is_some()
    {
        let port = std::env::var("PORT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(8787);
        tauri::async_runtime::block_on(async move {
            let server = start_server(
                CoreConfig {
                    bind: ([127, 0, 0, 1], port).into(),
                    ..Default::default()
                },
                Arc::new(ruztune_core::Headless),
            )
            .await
            .expect("Start headless server");
            println!("RuzTune listening on http://{}", server.addr);
            server.task.await.expect("Server task").expect("Serve HTTP")
        });
        return;
    }
    tauri::Builder::default()
        .setup(|app| {
            #[cfg(not(mobile))]
            let bridge = Arc::new(desktop::Desktop::new(app.handle().clone()));
            #[cfg(target_os = "android")]
            let bridge = Arc::new(android::Android(app.handle().clone()));
            #[cfg(target_os = "ios")]
            let bridge = Arc::new(ios::Ios);
            let server = tauri::async_runtime::block_on(start_server(
                CoreConfig {
                    data_dir: data_dir(app)?,
                    desktop: cfg!(not(mobile)),
                    ..Default::default()
                },
                bridge.clone(),
            ))?;
            let root = url::Url::parse(&format!("http://{}/", server.addr))?;
            #[cfg(target_os = "linux")]
            linux_mpris::start(server.commands.clone(), bridge.states.subscribe());
            #[cfg(target_os = "android")]
            {
                android::set_base_url(root.clone());
                android::set_commands(server.commands.clone());
            }
            #[cfg(target_os = "ios")]
            {
                ios::set_base_url(root.clone());
                ios::set_commands(server.commands.clone());
            }
            app.manage(server);
            let builder =
                WebviewWindowBuilder::new(app, "main", WebviewUrl::External(root.clone()))
                    .initialization_script(format!(
                        "window.__RUZTUNE_PLATFORM__ = {{os:'{}',mobile:{}}};",
                        std::env::consts::OS,
                        cfg!(mobile)
                    ))
                    .on_navigation(move |url| url.origin() == root.origin());
            #[cfg(not(mobile))]
            let builder = builder
                .title("RuzTune")
                .inner_size(1340., 860.)
                .disable_drag_drop_handler();
            let _main = builder.build()?;
            #[cfg(target_os = "ios")]
            ios::install(&_main)?;
            #[cfg(target_os = "linux")]
            _main.with_webview(|view| {
                use webkit2gtk::{SettingsExt, WebViewExt};
                if let Some(settings) = view.inner().settings() {
                    settings.set_media_playback_requires_user_gesture(false);
                }
            })?;
            #[cfg(not(mobile))]
            {
                bridge.start_global_hotkeys();
                if let Err(error) = tray::install(app, bridge) {
                    eprintln!("System tray unavailable: {error}");
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            #[cfg(mobile)]
            let _ = (window, event);
            #[cfg(not(mobile))]
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                window.app_handle().exit(0)
            }
        })
        .run(tauri::generate_context!())
        .expect("Run RuzTune");
}
