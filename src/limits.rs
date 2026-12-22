//! Shared request budget. Waiters always recheck state after waking.
use reqwest::header::HeaderMap;
use std::collections::{HashMap, VecDeque};
use tokio::time::{Duration, Instant};
const SECOND: Duration = Duration::from_secs(1);
const MAX: usize = 45;
#[derive(Clone, Copy)]
pub(crate) struct Route(pub &'static str, pub u64);
impl Route {
    pub fn new(name: &'static str, path: &str) -> Self {
        let mut parts = path.split('/').skip(1);
        let major = match parts.next() {
            Some("channels" | "guilds" | "webhooks") => parts
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or_default(),
            _ => 0,
        };
        Self(name, major)
    }
}
#[derive(Default)]
pub(crate) struct Limits {
    recent: VecDeque<Instant>,
    global: Option<Instant>,
    aliases: HashMap<&'static str, String>,
    buckets: HashMap<(String, u64), (u32, Instant)>,
}
impl Limits {
    fn key(&self, r: Route) -> (String, u64) {
        (
            self.aliases.get(r.0).cloned().unwrap_or_else(|| r.0.into()),
            r.1,
        )
    }
    pub fn reserve(&mut self, route: Route, now: Instant) -> Option<Instant> {
        if let Some(t) = self.global.filter(|t| *t > now) {
            return Some(t);
        }
        while self.recent.front().is_some_and(|t| *t + SECOND <= now) {
            self.recent.pop_front();
        }
        if self.recent.len() >= MAX {
            return Some(self.recent[0] + SECOND);
        }
        if let Some((left, until)) = self.buckets.get_mut(&self.key(route))
            && *until > now
        {
            if *left == 0 {
                return Some(*until);
            }
            *left -= 1;
        }
        self.recent.push_back(now);
        None
    }
    pub fn observe(
        &mut self,
        r: Route,
        h: &HeaderMap,
        delay: Option<f64>,
        global: bool,
        now: Instant,
    ) {
        let get = |key: &str| h.get(key).and_then(|s| s.to_str().ok());
        if let Some(id) = get("x-ratelimit-bucket")
            && self.aliases.get(r.0).map(String::as_str) != Some(id)
        {
            self.aliases.insert(r.0, id.into());
        }
        let seconds = delay.or_else(|| get("x-ratelimit-reset-after")?.parse().ok());
        let Some(secs) = seconds.filter(|s| (0.0..=86400.).contains(s)) else {
            return;
        };
        let until = now + Duration::from_secs_f64(secs) + Duration::from_millis(10);
        if global
            || get("x-ratelimit-global") == Some("true")
            || get("x-ratelimit-scope") == Some("global")
        {
            self.global = Some(self.global.map_or(until, |t| t.max(until)));
            return;
        }
        let left = if delay.is_some() {
            0
        } else if let Some(n) = get("x-ratelimit-remaining").and_then(|v| v.parse().ok()) {
            n
        } else {
            return;
        };
        if self.buckets.len() >= 4096 {
            self.buckets.retain(|_, (_, end)| *end > now)
        }
        let key = self.key(r);
        if self.buckets.len() >= 4096 && !self.buckets.contains_key(&key) {
            if left == 0 {
                self.global = Some(self.global.map_or(until, |t| t.max(until)))
            }
            return;
        }
        let entry = self.buckets.entry(key).or_insert((left, until));
        if entry.1 <= now {
            *entry = (left, until)
        } else {
            entry.0 = entry.0.min(left);
            entry.1 = entry.1.max(until)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rolling_limit() {
        let now = Instant::now();
        let mut l = Limits::default();
        let r = Route("x", 0);
        for _ in 0..MAX {
            assert!(l.reserve(r, now).is_none())
        }
        assert_eq!(l.reserve(r, now), Some(now + SECOND));
        assert_eq!(l.reserve(r, now + SECOND), None);
    }
    #[test]
    fn shared_buckets_and_global() {
        let now = Instant::now();
        let mut l = Limits::default();
        let mut h = HeaderMap::new();
        h.insert("x-ratelimit-bucket", "shared".parse().unwrap());
        h.insert("x-ratelimit-remaining", "1".parse().unwrap());
        h.insert("x-ratelimit-reset-after", "1.5".parse().unwrap());
        for name in ["a", "b"] {
            l.observe(Route(name, 1), &h, None, false, now)
        }
        assert_eq!(l.reserve(Route("a", 1), now), None);
        assert!(l.reserve(Route("b", 1), now).is_some());
        assert!(l.reserve(Route("b", 2), now).is_none());
        l.observe(Route("b", 2), &h, Some(3.), true, now);
        assert!(l.reserve(Route("c", 0), now + SECOND).is_some());
        assert!(l.reserve(Route("a", 1), now + SECOND * 4).is_none());
    }
}
