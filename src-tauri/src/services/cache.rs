//! Small TTL + LRU cache for brew command results (port of the Electron cache:
//! 100 entries max, per-call TTL on read, entries older than 5 min are purged).

use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
    time::{Duration, Instant},
};

pub const MAX_ENTRIES: usize = 100;
pub const MAX_AGE: Duration = Duration::from_secs(300);

struct Inner<V> {
    map: HashMap<String, (Instant, V)>,
    order: VecDeque<String>,
}

pub struct TtlCache<V: Clone> {
    inner: Mutex<Inner<V>>,
}

impl<V: Clone> Default for TtlCache<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: Clone> TtlCache<V> {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                map: HashMap::new(),
                order: VecDeque::new(),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner<V>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn get(&self, key: &str, ttl: Duration) -> Option<V> {
        let mut g = self.lock();
        let (ts, value) = g.map.get(key)?.clone();
        if ts.elapsed() > ttl {
            g.map.remove(key);
            g.order.retain(|k| k != key);
            return None;
        }
        g.order.retain(|k| k != key);
        g.order.push_back(key.to_owned());
        Some(value)
    }

    pub fn set(&self, key: String, value: V) {
        let mut g = self.lock();
        if g.map.contains_key(&key) {
            g.order.retain(|k| k != &key);
        } else if g.map.len() >= MAX_ENTRIES
            && let Some(oldest) = g.order.pop_front()
        {
            g.map.remove(&oldest);
        }
        g.order.push_back(key.clone());
        g.map.insert(key, (Instant::now(), value));
    }

    /// Drop entries older than `max_age`.
    pub fn purge(&self, max_age: Duration) {
        let mut g = self.lock();
        let stale: Vec<String> = g
            .map
            .iter()
            .filter(|(_, (ts, _))| ts.elapsed() > max_age)
            .map(|(k, _)| k.clone())
            .collect();
        for k in stale {
            g.map.remove(&k);
            g.order.retain(|o| o != &k);
        }
    }

    pub fn clear(&self) {
        let mut g = self.lock();
        g.map.clear();
        g.order.clear();
    }

    pub fn len(&self) -> usize {
        self.lock().map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_and_ttl_expiry() {
        let c = TtlCache::new();
        c.set("k".into(), 1);
        assert_eq!(c.get("k", Duration::from_secs(5)), Some(1));
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(c.get("k", Duration::from_millis(5)), None);
        assert!(c.is_empty());
    }

    #[test]
    fn evicts_least_recently_used_at_capacity() {
        let c = TtlCache::new();
        for i in 0..MAX_ENTRIES {
            c.set(format!("k{i}"), i);
        }
        // touch k0 so k1 becomes the oldest
        assert!(c.get("k0", Duration::from_secs(5)).is_some());
        c.set("new".into(), 999);
        assert_eq!(c.len(), MAX_ENTRIES);
        assert!(c.get("k1", Duration::from_secs(5)).is_none());
        assert!(c.get("k0", Duration::from_secs(5)).is_some());
        assert!(c.get("new", Duration::from_secs(5)).is_some());
    }

    #[test]
    fn purge_and_clear() {
        let c = TtlCache::new();
        c.set("a".into(), 1);
        std::thread::sleep(Duration::from_millis(15));
        c.set("b".into(), 2);
        c.purge(Duration::from_millis(10));
        assert_eq!(c.len(), 1);
        c.clear();
        assert!(c.is_empty());
    }
}
