use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use bytes::Bytes;
use tokio::sync::watch;

use crate::error::ViqrError;

#[derive(Clone)]
pub struct CachedEntry {
    pub body: Bytes,
    pub content_type: &'static str,
    pub cache_control: &'static str,
    pub disposition: Option<String>,
    pub etag: Option<String>,
    pub csp: Option<&'static str>,
    pub x_frame_deny: bool,
}

struct LruState {
    tick: u64,
    total_bytes: usize,
    by_key: HashMap<String, (u64, CachedEntry)>,
    order: BTreeMap<u64, String>,
}

pub struct MemoryLruCache {
    max_entries: usize,
    max_bytes: usize,
    state: Mutex<LruState>,
}

impl MemoryLruCache {
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            max_entries,
            max_bytes,
            state: Mutex::new(LruState {
                tick: 0,
                total_bytes: 0,
                by_key: HashMap::with_capacity(512),
                order: BTreeMap::new(),
            }),
        }
    }

    pub fn get(&self, key: &str) -> Option<CachedEntry> {
        if self.max_entries == 0 {
            return None;
        }
        let mut st = self.state.lock().expect("lru mutex");
        let (old_tick, entry) = st.by_key.get(key)?.clone();
        st.order.remove(&old_tick);
        st.tick += 1;
        let new_tick = st.tick;
        st.order.insert(new_tick, key.to_string());
        if let Some(slot) = st.by_key.get_mut(key) {
            slot.0 = new_tick;
        }
        Some(entry)
    }

    pub fn insert(&self, key: String, entry: CachedEntry) {
        if self.max_entries == 0 || entry.body.len() > self.max_bytes {
            return;
        }
        let entry_size = entry.body.len() + key.len() + 64;
        let mut st = self.state.lock().expect("lru mutex");

        if let Some((old_tick, old_entry)) = st.by_key.remove(&key) {
            st.order.remove(&old_tick);
            let old_size = old_entry.body.len() + key.len() + 64;
            st.total_bytes = st.total_bytes.saturating_sub(old_size);
        }

        while (st.by_key.len() >= self.max_entries
            || st.total_bytes.saturating_add(entry_size) > self.max_bytes)
            && !st.order.is_empty()
        {
            if let Some((_, oldest_key)) = st.order.pop_first() {
                if let Some((_, evicted)) = st.by_key.remove(&oldest_key) {
                    let ev_size = evicted.body.len() + oldest_key.len() + 64;
                    st.total_bytes = st.total_bytes.saturating_sub(ev_size);
                }
            }
        }

        st.tick += 1;
        let tick = st.tick;
        st.total_bytes += entry_size;
        st.order.insert(tick, key.clone());
        st.by_key.insert(key, (tick, entry));
    }
}

type InflightResult = Result<Bytes, ViqrError>;

pub struct Singleflight {
    map: Mutex<HashMap<String, watch::Receiver<Option<InflightResult>>>>,
}

impl Singleflight {
    pub fn new() -> Self {
        Self {
            map: Mutex::new(HashMap::new()),
        }
    }

    pub async fn run<F>(&self, key: &str, compute: F) -> InflightResult
    where
        F: FnOnce() -> InflightResult,
    {
        let existing_rx = {
            let mut guard = self.map.lock().expect("singleflight mutex");
            if let Some(rx) = guard.get(key) {
                Some(rx.clone())
            } else if guard.len() < 512 {
                let (tx, rx) = watch::channel(None);
                guard.insert(key.to_string(), rx);
                drop(guard);

                struct Cleanup<'a> {
                    sf: &'a Singleflight,
                    key: String,
                }
                impl Drop for Cleanup<'_> {
                    fn drop(&mut self) {
                        if let Ok(mut g) = self.sf.map.lock() {
                            g.remove(&self.key);
                        }
                    }
                }
                let _cleanup = Cleanup {
                    sf: self,
                    key: key.to_string(),
                };
                let res = compute();
                let _ = tx.send(Some(res.clone()));
                return res;
            } else {
                None
            }
        };

        if let Some(mut rx) = existing_rx {
            loop {
                if let Some(res) = rx.borrow().clone() {
                    return res;
                }
                if rx.changed().await.is_err() {
                    break;
                }
            }
        }

        compute()
    }
}
