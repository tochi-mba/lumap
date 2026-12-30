//! Per-sender upload rate limiting and 512 MB disk quota eviction for Phone Cast uploads.

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// Total disk budget for Phone Cast uploads (512 MB).
pub(super) const MAX_CAST_DIR_BYTES: u64 = 512 * 1024 * 1024;
const CAST_RATE_WINDOW: Duration = Duration::from_mins(1);
const CAST_MAX_UPLOADS_PER_WINDOW: usize = 10;
const CAST_MAX_TRACKED_SENDERS: usize = 256;

#[derive(Default)]
struct CastRateLimiter {
    per_ip: HashMap<IpAddr, VecDeque<Instant>>,
}

impl CastRateLimiter {
    fn allow(&mut self, ip: IpAddr, now: Instant) -> bool {
        self.per_ip.retain(|_, hits| {
            while hits
                .front()
                .is_some_and(|t| now.saturating_duration_since(*t) >= CAST_RATE_WINDOW)
            {
                hits.pop_front();
            }
            !hits.is_empty()
        });
        if !self.per_ip.contains_key(&ip) && self.per_ip.len() >= CAST_MAX_TRACKED_SENDERS {
            return false;
        }
        let hits = self.per_ip.entry(ip).or_default();
        if hits.len() >= CAST_MAX_UPLOADS_PER_WINDOW {
            return false;
        }
        hits.push_back(now);
        true
    }
}

/// Checks whether `ip` is within the per-sender cast upload rate limit.
pub(super) fn allow_upload_from(ip: IpAddr) -> bool {
    static LIMITER: OnceLock<Mutex<CastRateLimiter>> = OnceLock::new();
    LIMITER
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .allow(ip, Instant::now())
}

/// Evicts oldest files in `dir` until `current_total + incoming <= max_bytes`.
pub(super) fn enforce_dir_quota(dir: &Path, incoming: u64, max_bytes: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    let mut total = 0_u64;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let len = meta.len();
        let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        total = total.saturating_add(len);
        files.push((mtime, len, entry.path()));
    }
    if total.saturating_add(incoming) <= max_bytes {
        return;
    }
    files.sort_by_key(|(mtime, _, _)| *mtime);
    for (_, len, path) in files {
        if total.saturating_add(incoming) <= max_bytes {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn rate_limiter_caps_uploads_per_sender() {
        let mut lim = CastRateLimiter::default();
        let ip: IpAddr = "192.168.1.25".parse().unwrap();
        let other: IpAddr = "192.168.1.26".parse().unwrap();
        let now = Instant::now();
        for _ in 0..CAST_MAX_UPLOADS_PER_WINDOW {
            assert!(lim.allow(ip, now));
        }
        assert!(!lim.allow(ip, now));
        assert!(lim.allow(other, now));
        assert!(lim.allow(ip, now + CAST_RATE_WINDOW));
    }

    #[test]
    fn quota_evicts_oldest_files_first() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old.bin");
        let mid = dir.path().join("mid.bin");
        std::fs::write(&old, vec![0_u8; 60]).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&mid, vec![0_u8; 60]).unwrap();
        enforce_dir_quota(dir.path(), 50, 120);
        assert!(!old.exists(), "oldest file should be evicted");
        assert!(mid.exists(), "newer file should remain");
    }
}
