//! 13rew — Tauri 2 backend for the Homebrew GUI.

pub mod commands;
pub mod errors;
pub mod models;
pub mod platform;
pub mod services;
pub mod state;

use std::time::Duration;

use tauri::{Manager, RunEvent};
use tauri_plugin_autostart::MacosLauncher;

use crate::{
    platform::{tray, window},
    services::{cache, store::Store, updater},
    state::AppState,
};

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::brew::brew_execute,
            commands::brew::brew_info,
            commands::brew::brew_installed,
            commands::brew::brew_outdated,
            commands::brew::brew_search,
            commands::brew::brew_package_info,
            commands::brew::brew_install,
            commands::brew::brew_uninstall,
            commands::brew::brew_upgrade,
            commands::brew::brew_update,
            commands::brew::brew_untap,
            commands::brew::brew_logs,
            commands::brew::brew_leaves,
            commands::brew::brew_services_list,
            commands::brew::brew_services_action,
            commands::brew::brew_deps_tree,
            commands::brew::brew_deps_graph,
            commands::brew::brewfile_export,
            commands::brew::brewfile_import,
            commands::settings::settings_get,
            commands::settings::settings_set,
            commands::settings::settings_get_all,
            commands::system::notification_send,
            commands::system::update_check,
            commands::system::update_install,
            commands::system::app_info,
            commands::system::menubar_enable,
            commands::system::menubar_disable,
            commands::system::open_external,
        ])
        .setup(|app| {
            let handle = app.handle().clone();

            // Same file the Electron build used, so settings/logs carry over:
            // ~/Library/Application Support/13rew/config.json
            // Debug builds only: REW13_DATA_DIR lets dev/test runs use a throwaway
            // directory instead of the user's real settings. Ignored in release.
            let data_dir = if cfg!(debug_assertions) {
                std::env::var_os("REW13_DATA_DIR").map(std::path::PathBuf::from)
            } else {
                None
            }
            .map_or_else(|| app.path().data_dir().map(|d| d.join("13rew")), Ok)?;
            app.manage(AppState::new(Store::open(data_dir.join("config.json"))));

            let state = app.state::<AppState>();
            let menubar_only = state.store.get_bool("menubarOnly", false);
            let tray_enabled = state.store.get_bool("menubarEnabled", true);

            #[cfg(target_os = "macos")]
            if menubar_only && tray_enabled {
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            }

            // Menubar-only mode starts without a window (created on demand).
            if !(menubar_only && tray_enabled) {
                window::create_main(&handle)?;
            }
            if tray_enabled {
                tray::create(&handle)?;
            }

            tray::spawn_periodic(handle.clone());
            updater::spawn_periodic(handle.clone());

            // Purge stale cache entries every minute.
            tauri::async_runtime::spawn(async move {
                let mut tick = tokio::time::interval(Duration::from_secs(60));
                loop {
                    tick.tick().await;
                    handle.state::<AppState>().cache.purge(cache::MAX_AGE);
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building 13rew");

    app.run(|handle, event| match event {
        // Closing the last window keeps the app alive (macOS convention + tray).
        RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(),
        // Closing the window only hides it, so the page (and any running upgrade
        // with its progress modal) survives and is still there when reopened.
        RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::CloseRequested { api, .. },
            ..
        } if label == window::MAIN => {
            api.prevent_close();
            if let Some(w) = handle.get_webview_window(window::MAIN) {
                let _ = w.hide();
            }
        }
        // Dock icon clicked with no visible window.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen {
            has_visible_windows: false,
            ..
        } if !handle
            .state::<AppState>()
            .store
            .get_bool("menubarOnly", false) =>
        {
            window::show_main(handle);
        }
        _ => {}
    });
}
