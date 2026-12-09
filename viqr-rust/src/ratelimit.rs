use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const INVALID_REQUEST_PENALTY: u32 = 3;
pub const PNG_RENDER_COST: u32 = 2;

pub fn normalize_client_ip(raw_ip: Option<&str>) -> String {
    let Some(raw) = raw_ip else {
        return "unknown".to_string();
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "unknown".to_string();
    }
    let without_zone = trimmed.split('%').next().unwrap_or(trimmed);
    if let Ok(addr) = without_zone.parse::<IpAddr>() {
        return match addr {
            IpAddr::V4(v4) => v4.to_string(),
            IpAddr::V6(v6) => {
                if let Some(v4) = v6.to_ipv4_mapped() {
                    v4.to_string()
                } else {
                    let s = v6.segments();
                    format!("{:04x}:{:04x}:{:04x}:{:04x}::/64", s[0], s[1], s[2], s[3])
                }
            }
        };
    }
    without_zone.to_ascii_lowercase()
}

#[derive(Clone, Copy)]
pub enum RejectReason {
    DistinctAccounts,
    Tokens,
}

#[derive(Clone, Copy)]
pub struct RateDecision {
    pub allowed: bool,
    pub limit: u32,
    pub remaining: u32,
    pub reset_sec: u64,
    pub reason: Option<RejectReason>,
}

struct IpWindow {
    used: u32,
    start: Instant,
    accounts: HashSet<String>,
}

pub struct RateLimiter {
    window: Duration,
    max_tokens: u32,
    max_distinct_accounts: usize,
    max_entries: usize,
    map: Mutex<HashMap<String, IpWindow>>,
}

impl RateLimiter {
    pub fn new(max_tokens: u32, max_distinct_accounts: usize) -> Self {
        Self {
            window: Duration::from_secs(60),
            max_tokens,
            max_distinct_accounts,
            max_entries: 10_000,
            map: Mutex::new(HashMap::with_capacity(256)),
        }
    }

    pub fn max_distinct_accounts(&self) -> usize {
        self.max_distinct_accounts
    }

    pub fn consume(&self, ip: &str, cost: u32, account_key: Option<&str>) -> RateDecision {
        let now = Instant::now();
        let mut guard = self.map.lock().expect("rate limiter mutex");

        let expired = guard
            .get(ip)
            .map(|rec| now.duration_since(rec.start) >= self.window)
            .unwrap_or(true);

        if expired {
            if guard.len() >= self.max_entries {
                let win = self.window;
                guard.retain(|_, v| now.duration_since(v.start) < win);
                if guard.len() >= self.max_entries {
                    if let Some(any_key) = guard.keys().next().cloned() {
                        guard.remove(&any_key);
                    }
                }
            }
            guard.insert(
                ip.to_string(),
                IpWindow {
                    used: 0,
                    start: now,
                    accounts: HashSet::new(),
                },
            );
        }

        let rec = guard.get_mut(ip).unwrap();
        let elapsed = now.duration_since(rec.start);
        let reset_sec = self
            .window
            .saturating_sub(elapsed)
            .as_secs_f64()
            .ceil()
            .max(1.0) as u64;

        if let Some(acc) = account_key {
            if !rec.accounts.contains(acc) && rec.accounts.len() >= self.max_distinct_accounts {
                rec.used = self.max_tokens;
                return RateDecision {
                    allowed: false,
                    limit: self.max_tokens,
                    remaining: 0,
                    reset_sec,
                    reason: Some(RejectReason::DistinctAccounts),
                };
            }
        }

        if rec.used.saturating_add(cost) > self.max_tokens {
            rec.used = self.max_tokens;
            return RateDecision {
                allowed: false,
                limit: self.max_tokens,
                remaining: 0,
                reset_sec,
                reason: Some(RejectReason::Tokens),
            };
        }

        rec.used += cost;
        if let Some(acc) = account_key {
            if !rec.accounts.contains(acc) {
                rec.accounts.insert(acc.to_string());
            }
        }

        RateDecision {
            allowed: true,
            limit: self.max_tokens,
            remaining: self.max_tokens.saturating_sub(rec.used),
            reset_sec,
            reason: None,
        }
    }
}
