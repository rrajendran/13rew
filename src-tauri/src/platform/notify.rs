//! Native notifications, gated on the user's `notifications` setting.

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::state::AppState;

pub fn send(app: &AppHandle, title: &str, body: &str) {
    if !app
        .state::<AppState>()
        .store
        .get_bool("notifications", true)
    {
        return;
    }
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        eprintln!("[notify] {e}");
    }
}
