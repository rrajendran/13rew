//! Persistent settings (replaces `electron-store` access over IPC).

use serde_json::{Value, json};
use tauri::State;

use crate::{services::validate, state::AppState};

const MAX_VALUE_BYTES: usize = 64 * 1024;

#[tauri::command]
pub async fn settings_get(state: State<'_, AppState>, key: String) -> Result<Value, String> {
    validate::settings_key(&key).or_else(|e| if key == "logs" { Ok("logs") } else { Err(e) })?;
    Ok(state.store.get(&key).unwrap_or(Value::Null))
}

#[tauri::command]
pub async fn settings_set(
    state: State<'_, AppState>,
    key: String,
    value: Value,
) -> Result<bool, String> {
    validate::settings_key(&key)?;
    if key == "brewPath" {
        let path = value.as_str().ok_or("brewPath must be a string")?;
        validate::brew_path(path)?;
    }
    let size = serde_json::to_string(&value)
        .map(|s| s.len())
        .unwrap_or(usize::MAX);
    if size > MAX_VALUE_BYTES {
        return Err("Setting value is too large".into());
    }
    state.store.set(&key, value);
    Ok(true)
}

#[tauri::command]
pub async fn settings_get_all(state: State<'_, AppState>) -> Result<Value, String> {
    let s = &state.store;
    Ok(json!({
        "brewPath": s.get_str("brewPath").unwrap_or_else(|| state.detected_brew_path.clone()),
        "autoUpdate": s.get_bool("autoUpdate", false),
        "appUpdateCheck": s.get_bool("appUpdateCheck", true),
        "notifications": s.get_bool("notifications", true),
        "theme": s.get_str("theme").unwrap_or_else(|| "night-drive".into()),
        "safeMode": s.get_bool("safeMode", true),
        "sidebarCollapsed": s.get_bool("sidebarCollapsed", false),
        "upgradeTimeoutMinutes": s.get("upgradeTimeoutMinutes").unwrap_or(json!(10)),
    }))
}
