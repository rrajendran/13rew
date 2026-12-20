//! Notifications, updates, menubar toggle and external links.

use serde_json::{Value, json};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    platform::{notify, tray},
    services::updater,
    state::AppState,
};

#[tauri::command]
pub async fn notification_send(
    app: AppHandle,
    title: String,
    body: String,
) -> Result<bool, String> {
    if title.len() > 200 || body.len() > 2000 {
        return Err("Notification text too long".into());
    }
    notify::send(&app, &title, &body);
    Ok(true)
}

/// User-initiated update check; progress/result arrive as `update:*` events.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Value, String> {
    tauri::async_runtime::spawn(async move { updater::check(&app, true).await });
    Ok(json!({ "success": true }))
}

/// Install the downloaded update and relaunch. Only returns on failure.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<Value, String> {
    match updater::install(&app).await {
        Ok(()) => Ok(json!({ "success": true })),
        Err(error) => Ok(json!({ "success": false, "error": error })),
    }
}

#[tauri::command]
pub async fn app_info(app: AppHandle) -> Result<Value, String> {
    let info = app.package_info();
    Ok(json!({ "name": info.name, "version": info.version.to_string() }))
}

#[tauri::command]
pub async fn menubar_enable(app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    tray::create(&app).map_err(|e| e.to_string())?;
    state.store.set("menubarEnabled", json!(true));
    Ok(true)
}

#[tauri::command]
pub async fn menubar_disable(app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    // Without a tray, menubar-only mode would leave no way to reach the app.
    if state.store.get_bool("menubarOnly", false) {
        tray::set_background_mode(&app, false);
    }
    tray::destroy(&app);
    state.store.set("menubarEnabled", json!(false));
    Ok(true)
}

/// Open an http(s) link in the default browser (replaces `window.open`).
#[tauri::command]
pub async fn open_external(app: AppHandle, url: String) -> Result<(), String> {
    let ok = url.len() <= 2048
        && (url.starts_with("https://") || url.starts_with("http://"))
        && !url.chars().any(|c| c.is_control() || c.is_whitespace());
    if !ok {
        return Err("Only http(s) links can be opened".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}
