//! Shared application state, registered with `app.manage(...)`.

use std::sync::atomic::{AtomicBool, AtomicUsize};

use crate::{
    models::BrewOutput,
    services::{
        brew::{self, DEFAULT_BREW_PATH},
        cache::TtlCache,
        store::Store,
        updater::PendingUpdate,
    },
};

/// Tray/background operation flags and last-known counts.
#[derive(Default)]
pub struct TrayState {
    pub updating: AtomicBool,
    pub upgrading: AtomicBool,
    pub checking_outdated: AtomicBool,
    pub total: AtomicUsize,
    pub outdated: AtomicUsize,
}

#[derive(Default)]
pub struct UpdaterState {
    pub checking: AtomicBool,
    pub pending: tokio::sync::Mutex<Option<PendingUpdate>>,
}

pub struct AppState {
    pub store: Store,
    pub cache: TtlCache<BrewOutput>,
    pub detected_brew_path: String,
    pub tray: TrayState,
    pub updater: UpdaterState,
}

impl AppState {
    pub fn new(store: Store) -> Self {
        let saved = store.get_str("brewPath");
        let detected = brew::detect_brew_path(saved.as_deref());
        // Persist a newly discovered path, as the Electron build did.
        if let Some(p) = &detected
            && saved.as_deref() != Some(p.as_str())
        {
            store.set("brewPath", serde_json::json!(p));
        }
        Self {
            store,
            cache: TtlCache::new(),
            detected_brew_path: detected.unwrap_or_else(|| DEFAULT_BREW_PATH.to_owned()),
            tray: TrayState::default(),
            updater: UpdaterState::default(),
        }
    }

    /// Configured brew path, falling back to the one detected at startup.
    pub fn brew_path(&self) -> String {
        self.store
            .get_str("brewPath")
            .unwrap_or_else(|| self.detected_brew_path.clone())
    }
}
