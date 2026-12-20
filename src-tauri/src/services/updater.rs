//! Application updates via the official Tauri updater plugin.
//!
//! Emits the same renderer events as the Electron `electron-updater` build
//! (`update:checking|available|not-available|download-progress|downloaded|error`)
//! so existing listeners keep working. Signatures are verified by the plugin
//! against the public key embedded in `tauri.conf.json`; unsigned or
//! mis-signed artifacts are rejected during download and never installed.

use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;

use crate::{platform::notify, state::AppState};

pub const EV_CHECKING: &str = "update:checking";
pub const EV_AVAILABLE: &str = "update:available";
pub const EV_NOT_AVAILABLE: &str = "update:not-available";
pub const EV_PROGRESS: &str = "update:download-progress";
pub const EV_DOWNLOADED: &str = "update:downloaded";
pub const EV_ERROR: &str = "update:error";

const STARTUP_DELAY: Duration = Duration::from_secs(5);
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// A verified, downloaded update waiting for the user to restart.
pub struct PendingUpdate {
    pub update: tauri_plugin_updater::Update,
    pub bytes: Vec<u8>,
}

/// Dev builds (`cargo tauri dev`) are not installed packages, so skip real checks.
fn checks_enabled() -> bool {
    !cfg!(debug_assertions)
}

fn emit(app: &AppHandle, event: &str, payload: serde_json::Value) {
    let _ = app.emit(event, payload);
}

/// Check for an update and, if one exists, download + verify it.
/// `user_initiated` controls whether failures / "up to date" are surfaced.
pub async fn check(app: &AppHandle, user_initiated: bool) {
    let state = app.state::<AppState>();
    let current = app.package_info().version.to_string();

    if !checks_enabled() {
        if user_initiated {
            emit(
                app,
                EV_NOT_AVAILABLE,
                json!({ "version": current, "devBuild": true }),
            );
        }
        return;
    }
    // One check/download at a time.
    if state.updater.checking.swap(true, Ordering::SeqCst) {
        return;
    }
    emit(app, EV_CHECKING, json!({}));

    let result = check_inner(app, &current, user_initiated).await;
    state.updater.checking.store(false, Ordering::SeqCst);

    if let Err(message) = result {
        eprintln!("[updater] {message}");
        // Background failures (offline, feed unavailable) are logged, not shown.
        if user_initiated {
            emit(app, EV_ERROR, json!({ "message": message }));
        }
    }
}

async fn check_inner(app: &AppHandle, current: &str, user_initiated: bool) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        if user_initiated {
            emit(app, EV_NOT_AVAILABLE, json!({ "version": current }));
        }
        return Ok(());
    };

    emit(
        app,
        EV_AVAILABLE,
        json!({
            "version": update.version,
            "currentVersion": update.current_version,
            "notes": update.body,
            "date": update.date.map(|d| d.to_string()),
        }),
    );
    notify::send(
        app,
        "13rew Update Available",
        &format!(
            "Version {} is being downloaded in the background.",
            update.version
        ),
    );

    let started = Instant::now();
    let mut transferred: u64 = 0;
    let mut last_percent: i64 = -1;
    let bytes = update
        .download(
            |chunk, total| {
                transferred += chunk as u64;
                let percent = total
                    .filter(|t| *t > 0)
                    .map(|t| ((transferred as f64 / t as f64) * 100.0).round() as i64)
                    .unwrap_or(0);
                if percent != last_percent {
                    last_percent = percent;
                    let secs = started.elapsed().as_secs_f64().max(0.001);
                    emit(
                        app,
                        EV_PROGRESS,
                        json!({
                            "percent": percent,
                            "bytesPerSecond": (transferred as f64 / secs) as u64,
                            "transferred": transferred,
                            "total": total.unwrap_or(0),
                        }),
                    );
                }
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;

    let version = update.version.clone();
    *app.state::<AppState>().updater.pending.lock().await = Some(PendingUpdate { update, bytes });
    emit(app, EV_DOWNLOADED, json!({ "version": version }));
    notify::send(
        app,
        "13rew Update Ready",
        &format!("Version {version} is ready. Restart 13rew to install it."),
    );
    Ok(())
}

/// Install the downloaded update and relaunch. Only returns on failure.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let pending = app
        .state::<AppState>()
        .updater
        .pending
        .lock()
        .await
        .take()
        .ok_or_else(|| "No update has been downloaded yet".to_owned())?;
    pending
        .update
        .install(&pending.bytes)
        .map_err(|e| e.to_string())?;
    app.restart()
}

/// First check shortly after launch, then every 6 hours, honouring `appUpdateCheck`.
pub fn spawn_periodic(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        loop {
            if app
                .state::<AppState>()
                .store
                .get_bool("appUpdateCheck", true)
            {
                check(&app, false).await;
            }
            tokio::time::sleep(CHECK_INTERVAL).await;
        }
    });
}
