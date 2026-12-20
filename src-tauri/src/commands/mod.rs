//! Tauri commands — the typed IPC surface (replaces Electron `ipcMain.handle`).
//!
//! Every name here must also be listed in `build.rs` (`COMMANDS`) and granted
//! in `capabilities/default.json`; anything not listed is unreachable from JS.

pub mod brew;
pub mod settings;
pub mod system;

use serde_json::Value;
use tauri::{AppHandle, Emitter, Runtime};

/// Event emitter handed to services so they stay independent of Tauri types.
pub(crate) fn emitter<R: Runtime>(app: &AppHandle<R>) -> impl Fn(&str, Value) + Send + Sync + '_ {
    move |event, payload| {
        let _ = app.emit(event, payload);
    }
}
