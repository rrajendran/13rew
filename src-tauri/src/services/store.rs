//! Flat JSON key/value store, file-compatible with the Electron `electron-store`
//! file (`~/Library/Application Support/13rew/config.json`) so existing user
//! settings, theme and action logs carry over unchanged.

use serde_json::{Map, Value};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

pub struct Store {
    path: PathBuf,
    data: Mutex<Map<String, Value>>,
}

impl Store {
    /// Open (or lazily create) the store. An unreadable/corrupt file is moved
    /// aside to `config.json.corrupt` rather than silently overwritten.
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let data = match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(Value::Object(map)) => map,
                _ => {
                    let _ = fs::rename(&path, path.with_extension("json.corrupt"));
                    Map::new()
                }
            },
            Err(_) => Map::new(),
        };
        Self {
            path,
            data: Mutex::new(data),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Map<String, Value>> {
        self.data.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        self.lock().get(key).cloned()
    }

    pub fn get_str(&self, key: &str) -> Option<String> {
        self.get(key)
            .and_then(|v| v.as_str().map(str::to_owned))
            .filter(|s| !s.is_empty())
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        self.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
    }

    pub fn get_f64(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(|v| match v {
            Value::Number(n) => n.as_f64(),
            Value::String(s) => s.trim().parse().ok(),
            _ => None,
        })
    }

    pub fn set(&self, key: &str, value: Value) {
        self.modify(|m| {
            m.insert(key.to_owned(), value);
        });
    }

    /// Run `f` against the map under the lock, then persist atomically.
    pub fn modify<R>(&self, f: impl FnOnce(&mut Map<String, Value>) -> R) -> R {
        let mut guard = self.lock();
        let result = f(&mut guard);
        if let Err(e) = persist(&self.path, &guard) {
            eprintln!("[store] failed to persist {}: {e}", self.path.display());
        }
        result
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Write to a temp file in the same directory, then rename (atomic on APFS).
fn persist(path: &Path, map: &Map<String, Value>) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(map)?)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_existing_electron_store_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.json");
        fs::write(
            &p,
            r#"{
	"brewPath": "/opt/homebrew/bin/brew",
	"theme": "overdrive",
	"sidebarCollapsed": true,
	"logs": [{"timestamp":"2025-01-01T00:00:00.000Z","action":"install","target":"wget","success":true,"error":null}],
	"upgradeTimeoutMinutes": "15"
}"#,
        )
        .unwrap();
        let s = Store::open(&p);
        assert_eq!(s.get_str("theme").as_deref(), Some("overdrive"));
        assert!(s.get_bool("sidebarCollapsed", false));
        assert_eq!(s.get_f64("upgradeTimeoutMinutes"), Some(15.0));
        assert_eq!(s.get("logs").unwrap().as_array().unwrap().len(), 1);
    }

    #[test]
    fn set_persists_and_preserves_unknown_keys() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sub").join("config.json");
        let s = Store::open(&p);
        s.set("theme", json!("steady-cruise"));
        s.set("custom", json!({"a": 1}));
        let reopened = Store::open(&p);
        assert_eq!(reopened.get_str("theme").as_deref(), Some("steady-cruise"));
        assert_eq!(reopened.get("custom"), Some(json!({"a": 1})));
        assert!(!p.with_extension("json.tmp").exists());
    }

    #[test]
    fn corrupt_file_is_moved_aside() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.json");
        fs::write(&p, "{not json").unwrap();
        let s = Store::open(&p);
        assert!(s.get("theme").is_none());
        assert!(p.with_extension("json.corrupt").exists());
    }

    #[test]
    fn defaults_when_missing_or_wrong_type() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(dir.path().join("config.json"));
        assert!(s.get_bool("notifications", true));
        s.set("notifications", json!("yes"));
        assert!(s.get_bool("notifications", true)); // wrong type -> default
    }
}
