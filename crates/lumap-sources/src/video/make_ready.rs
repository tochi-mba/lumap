//! Planner, cache-eviction policy, live-show gating, and UI copy for background
//! *Films made ready* transcode copies.
//!
//! Pure Rust with no subprocess spawning and no filesystem deletion. Captures the core rules
//! from `todo/films-made-ready.md`:
//!
//! - Every copy is keyed by source path, file size, modified timestamp, target dimensions, and
//!   chosen intra-frame format (`Mjpeg`, `ProRes`, or `Hap`).
//! - While a copy is building, playback uses the original film immediately without blocking.
//! - During a live show, no copy starts and any in-progress copy pauses with the pill
//!   `"Waits until after the show"`.
//! - Films longer than 20 minutes stay as they are.
//! - Total cache stays within the configured limit (default 20 GB), evicting oldest entries
//!   first. Clearing the cache is gated by [`is_safe_cache_clear_target`] so only lumap's own
//!   marked cache folder can ever be removed.
//! - Picture-folder windowing keeps decoded nearby frames within 64 MB.

use std::path::{Component, Path, PathBuf};

/// Default disk cap for ready-to-play copies (20 GB).
pub const DEFAULT_CACHE_LIMIT_BYTES: u64 = 20 * 1024 * 1024 * 1024;
/// Films longer than 20 minutes stay as originals instead of duplicating on disk.
pub const MAX_FILM_DURATION_SECS: f64 = 20.0 * 60.0;
/// Memory cap for decoded frames kept near the active picture in a folder sequence (64 MB).
pub const IMAGE_SEQ_CACHE_LIMIT_BYTES: u64 = 64 * 1024 * 1024;
/// Target upper bound for jump-to-frame latency once a copy is ready (ms).
pub const MAX_JUMP_LATENCY_MS: u64 = 100;
/// Sentinel file that must exist inside lumap's cache folder before *Clear them* may run.
pub const CACHE_MARKER_FILE: &str = ".lumap-ready-cache";

/// Hover text explaining the background copy pill.
pub const PILL_HOVER_MSG: &str =
    "lumap is making its own copy so this film starts and jumps at once. You can use it meanwhile.";
/// Pill text while encoding is paused or deferred for a live show.
pub const WAITING_LIVE_MSG: &str = "Waits until after the show";
/// Plain fallback text when disk or cache limits prevent making a copy.
pub const NO_SPACE_MSG: &str =
    "No room to get this film ready. It plays as it is. Free space or raise the limit in Settings.";
/// Plain fallback text when ffmpeg is missing or fails.
pub const FAILED_MSG: &str = "Could not get this film ready. It plays as it is.";
/// Confirmation sentence shown before clearing lumap's cache folder.
pub const CLEAR_CONFIRM_MSG: &str = "Films will be made ready again when used";

/// Intra-frame formats evaluated for instant start and seek on ready-to-play copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ReadyFormat {
    /// Motion JPEG intra-frame video (widely writable by bundled LGPL ffmpeg builds).
    #[default]
    Mjpeg,
    /// Apple `ProRes` intra-frame video (editing mezzanine; larger files).
    ProRes,
    /// GPU-oriented Hap intra-frame video (requires Snappy/Hap encoder support).
    Hap,
}

impl ReadyFormat {
    /// Short lowercase identifier for cache keys and file extensions.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Mjpeg => "mjpeg",
            Self::ProRes => "prores",
            Self::Hap => "hap",
        }
    }

    /// Approximate container extension for cached copies.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Mjpeg | Self::ProRes | Self::Hap => "mov",
        }
    }

    /// Whether a minimal bundled LGPL ffmpeg build can normally write this format out of the box.
    #[must_use]
    pub const fn bundled_lgpl_friendly(self) -> bool {
        matches!(self, Self::Mjpeg | Self::ProRes)
    }
}

/// Deterministic cache key describing one source film and target output profile.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReadyCacheKey {
    /// Compact 128-bit hex hash computed from source metadata and target profile.
    pub digest: String,
    /// Target output width in pixels.
    pub target_width: u32,
    /// Target output height in pixels.
    pub target_height: u32,
    /// Chosen intra-frame format.
    pub format: ReadyFormat,
}

impl ReadyCacheKey {
    /// Builds a stable hex digest from path, file size, modified time, target size, and format.
    #[must_use]
    pub fn compute(
        source_path: &Path,
        source_size_bytes: u64,
        modified_unix_secs: u64,
        target_width: u32,
        target_height: u32,
        format: ReadyFormat,
    ) -> Self {
        let mut h1 = 0xcbf2_9ce4_8422_2325_u64;
        let mut h2 = 0x8422_2325_cbf2_9ce4_u64;
        let norm_path = source_path.to_string_lossy();
        for &b in norm_path.as_bytes() {
            h1 = fnv_mix(h1, u64::from(b));
            h2 = fnv_mix(h2, u64::from(b.wrapping_add(17)));
        }
        for val in [
            source_size_bytes,
            modified_unix_secs,
            u64::from(target_width),
            u64::from(target_height),
        ] {
            for b in val.to_le_bytes() {
                h1 = fnv_mix(h1, u64::from(b));
                h2 = fnv_mix(h2, u64::from(b.rotate_left(3)));
            }
        }
        for &b in format.slug().as_bytes() {
            h1 = fnv_mix(h1, u64::from(b));
            h2 = fnv_mix(h2, u64::from(b));
        }
        Self {
            digest: format!("{h1:016x}{h2:016x}"),
            target_width,
            target_height,
            format,
        }
    }

    /// Relative cache file name (contains no user path fragments).
    #[must_use]
    pub fn file_name(&self) -> String {
        format!("{}.{}", self.digest, self.format.extension())
    }
}

fn fnv_mix(hash: u64, byte: u64) -> u64 {
    (hash ^ byte).wrapping_mul(0x0100_0000_01b3)
}

/// Inputs inspected before queuing a background ready-copy job.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadyPlanInput {
    /// Original film path.
    pub source_path: PathBuf,
    /// Original file size in bytes.
    pub source_size_bytes: u64,
    /// Original last-modified timestamp (seconds since Unix epoch).
    pub modified_unix_secs: u64,
    /// Film duration in seconds.
    pub duration_secs: f64,
    /// Target frame width (already clamped to wall/projector needs).
    pub target_width: u32,
    /// Target frame height (already clamped to wall/projector needs).
    pub target_height: u32,
    /// Format selected for ready copies.
    pub format: ReadyFormat,
    /// Estimated encoded output size in bytes.
    pub estimated_output_bytes: u64,
    /// Configured cache limit in bytes (default 20 GB).
    pub cache_limit_bytes: u64,
    /// Free space currently available on the cache volume in bytes.
    pub free_disk_bytes: u64,
    /// True when the exact cache entry already exists on disk.
    pub already_cached: bool,
    /// True when a usable `ffmpeg` binary is present.
    pub ffmpeg_available: bool,
    /// True while a live show is running.
    pub in_live_show: bool,
}

/// Planner outcome for one film.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadyPlan {
    /// Open the cached copy immediately.
    UseCachedCopy {
        /// Key matching the cached file.
        key: ReadyCacheKey,
    },
    /// Queue a low-priority background transcode (playing the original until done).
    Encode {
        /// Key under which the completed copy will be stored.
        key: ReadyCacheKey,
    },
    /// Wait until the live show ends before starting work.
    WaitForLiveShow {
        /// Key queued to run after the show.
        key: ReadyCacheKey,
        /// Plain pill message.
        message: &'static str,
    },
    /// Film exceeds [`MAX_FILM_DURATION_SECS`]; play as is.
    SkipTooLong,
    /// No `ffmpeg` available; play as is.
    SkipNoEncoder {
        /// Plain fallback message.
        message: &'static str,
    },
    /// Not enough cache budget or free disk space; play as is.
    SkipNoDiskSpace {
        /// Plain fallback message.
        message: &'static str,
    },
}

/// Decides whether to reuse a cached copy, start encoding, wait for a live show, or play as is.
#[must_use]
pub fn plan_make_ready(input: &ReadyPlanInput) -> ReadyPlan {
    let key = ReadyCacheKey::compute(
        &input.source_path,
        input.source_size_bytes,
        input.modified_unix_secs,
        input.target_width,
        input.target_height,
        input.format,
    );
    if input.already_cached {
        return ReadyPlan::UseCachedCopy { key };
    }
    if input.in_live_show {
        return ReadyPlan::WaitForLiveShow {
            key,
            message: WAITING_LIVE_MSG,
        };
    }
    if !input.duration_secs.is_finite()
        || input.duration_secs <= 0.0
        || input.duration_secs > MAX_FILM_DURATION_SECS
    {
        return ReadyPlan::SkipTooLong;
    }
    if !input.ffmpeg_available {
        return ReadyPlan::SkipNoEncoder {
            message: FAILED_MSG,
        };
    }
    if input.estimated_output_bytes > input.cache_limit_bytes
        || input.estimated_output_bytes > input.free_disk_bytes
    {
        return ReadyPlan::SkipNoDiskSpace {
            message: NO_SPACE_MSG,
        };
    }
    ReadyPlan::Encode { key }
}

/// Chooses the path playback should open right now (cached copy when ready, original otherwise).
#[must_use]
pub fn active_playback_path<'a>(original: &'a Path, ready_copy: Option<&'a Path>) -> &'a Path {
    ready_copy.unwrap_or(original)
}

/// Lifecycle state for one film's background ready-copy job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadyJobState {
    /// No job running or needed.
    Idle,
    /// Deferred or paused while a live show runs.
    WaitingAfterShow {
        /// Preserved progress percentage (`0..=100`).
        percent: u8,
    },
    /// Actively encoding in the background.
    Preparing {
        /// Current progress percentage (`0..=100`).
        percent: u8,
    },
    /// Completed copy ready to open.
    Ready {
        /// Path of the completed copy inside lumap's cache folder.
        cache_path: PathBuf,
    },
    /// Failed or skipped; film continues playing as is.
    Fallback {
        /// Plain user-facing sentence.
        message: &'static str,
        /// Technical reason kept for logs.
        log_reason: String,
    },
}

impl ReadyJobState {
    /// Plain pill label shown on the tile and card (`None` when idle or finished).
    #[must_use]
    pub fn pill_text(&self) -> Option<String> {
        match self {
            Self::Preparing { percent } => Some(format!("Getting ready {} %", (*percent).min(100))),
            Self::WaitingAfterShow { .. } => Some(WAITING_LIVE_MSG.to_owned()),
            Self::Idle | Self::Ready { .. } | Self::Fallback { .. } => None,
        }
    }

    /// Pauses an active job when a live show starts without losing progress.
    pub fn pause_for_live_show(&mut self) {
        if let Self::Preparing { percent } = *self {
            *self = Self::WaitingAfterShow {
                percent: percent.min(100),
            };
        }
    }

    /// Resumes a paused job after the live show ends.
    pub fn resume_after_show(&mut self) {
        if let Self::WaitingAfterShow { percent } = *self {
            *self = Self::Preparing {
                percent: percent.min(100),
            };
        }
    }

    /// Updates progress percentage (`0..=100`) while preparing.
    pub fn set_progress(&mut self, percent: u8) {
        let pct = percent.min(100);
        if let Self::Preparing { percent: p } | Self::WaitingAfterShow { percent: p } = self {
            *p = pct;
        }
    }
}

/// Metadata for one existing entry in lumap's ready-copy cache folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheEntry {
    /// Cache key digest.
    pub digest: String,
    /// Size on disk in bytes.
    pub size_bytes: u64,
    /// Last access timestamp (seconds since Unix epoch).
    pub last_used_unix_secs: u64,
}

/// Result of computing oldest-first eviction to make room for a new copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionPlan {
    /// True when freeing `evict_digests` brings total size within `limit_bytes`.
    pub fits: bool,
    /// Digests to remove, oldest-used first.
    pub evict_digests: Vec<String>,
    /// Total bytes freed by removing `evict_digests`.
    pub bytes_freed: u64,
}

/// Computes which oldest-used cache entries must be evicted to store `needed_bytes` within
/// `limit_bytes`.
#[must_use]
pub fn plan_evictions(entries: &[CacheEntry], limit_bytes: u64, needed_bytes: u64) -> EvictionPlan {
    if needed_bytes > limit_bytes {
        return EvictionPlan {
            fits: false,
            evict_digests: Vec::new(),
            bytes_freed: 0,
        };
    }
    let mut used: u64 = entries
        .iter()
        .map(|e| e.size_bytes)
        .fold(0, u64::saturating_add);
    if used.saturating_add(needed_bytes) <= limit_bytes {
        return EvictionPlan {
            fits: true,
            evict_digests: Vec::new(),
            bytes_freed: 0,
        };
    }
    let mut sorted: Vec<&CacheEntry> = entries.iter().collect();
    sorted.sort_by(|a, b| {
        a.last_used_unix_secs
            .cmp(&b.last_used_unix_secs)
            .then_with(|| a.digest.cmp(&b.digest))
    });
    let mut evict_digests = Vec::new();
    let mut bytes_freed = 0_u64;
    for entry in sorted {
        if used.saturating_add(needed_bytes) <= limit_bytes {
            break;
        }
        evict_digests.push(entry.digest.clone());
        used = used.saturating_sub(entry.size_bytes);
        bytes_freed = bytes_freed.saturating_add(entry.size_bytes);
    }
    EvictionPlan {
        fits: used.saturating_add(needed_bytes) <= limit_bytes,
        evict_digests,
        bytes_freed,
    }
}

/// Guards *Clear them* so only lumap's own marked cache folder (never a root or user media
/// folder) may ever be removed.
#[must_use]
pub fn is_safe_cache_clear_target(
    cache_dir: &Path,
    marker_present: bool,
    user_media_dirs: &[PathBuf],
) -> bool {
    if !marker_present || cache_dir.as_os_str().is_empty() {
        return false;
    }
    // Reject bare root paths or paths with parent traversal (`..`).
    let mut normal_count = 0_usize;
    for comp in cache_dir.components() {
        match comp {
            Component::ParentDir => return false,
            Component::Normal(_) => normal_count += 1,
            Component::RootDir | Component::Prefix(_) | Component::CurDir => {}
        }
    }
    if normal_count == 0 {
        return false;
    }
    for media_dir in user_media_dirs {
        if media_dir.as_os_str().is_empty() {
            continue;
        }
        if cache_dir == media_dir.as_path()
            || cache_dir.starts_with(media_dir)
            || media_dir.starts_with(cache_dir)
        {
            return false;
        }
    }
    true
}

/// Formats the Settings summary line (e.g. `"Films made ready: 3.2 GB of 20 GB"`).
#[must_use]
pub fn format_cache_usage(used_bytes: u64, limit_bytes: u64) -> String {
    let gb = 1024.0 * 1024.0 * 1024.0;
    let used_gb = used_bytes as f64 / gb;
    let limit_gb = limit_bytes as f64 / gb;
    format!("Films made ready: {used_gb:.1} GB of {limit_gb:.0} GB")
}

/// Computes an inclusive-exclusive frame index range `(start, end)` around `focus_index`
/// keeping total decoded frame bytes within `budget_bytes` (e.g. [`IMAGE_SEQ_CACHE_LIMIT_BYTES`]).
#[must_use]
pub fn select_sequence_window(
    frame_bytes: u64,
    total_frames: usize,
    focus_index: usize,
    budget_bytes: u64,
) -> (usize, usize) {
    if total_frames == 0 || frame_bytes == 0 || budget_bytes == 0 {
        return (0, 0);
    }
    let max_frames = (budget_bytes / frame_bytes).max(1) as usize;
    let count = max_frames.min(total_frames);
    let focus = focus_index.min(total_frames - 1);
    let half = count / 2;
    let start = focus.saturating_sub(half).min(total_frames - count);
    (start, start + count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input() -> ReadyPlanInput {
        ReadyPlanInput {
            source_path: PathBuf::from("shows/clip.mp4"),
            source_size_bytes: 50_000_000,
            modified_unix_secs: 1_700_000_000,
            duration_secs: 120.0,
            target_width: 1920,
            target_height: 1080,
            format: ReadyFormat::Mjpeg,
            estimated_output_bytes: 300_000_000,
            cache_limit_bytes: DEFAULT_CACHE_LIMIT_BYTES,
            free_disk_bytes: 50_000_000_000,
            already_cached: false,
            ffmpeg_available: true,
            in_live_show: false,
        }
    }

    #[test]
    fn cache_key_is_deterministic_and_tracks_metadata() {
        let a = ReadyCacheKey::compute(Path::new("a.mp4"), 100, 10, 1920, 1080, ReadyFormat::Mjpeg);
        let b = ReadyCacheKey::compute(Path::new("a.mp4"), 100, 10, 1920, 1080, ReadyFormat::Mjpeg);
        let c = ReadyCacheKey::compute(Path::new("a.mp4"), 101, 10, 1920, 1080, ReadyFormat::Mjpeg);
        let d = ReadyCacheKey::compute(Path::new("a.mp4"), 100, 10, 1280, 720, ReadyFormat::Mjpeg);
        assert_eq!(a, b);
        assert_ne!(a.digest, c.digest);
        assert_ne!(a.digest, d.digest);
        assert_eq!(
            Path::new(&a.file_name())
                .extension()
                .and_then(std::ffi::OsStr::to_str),
            Some("mov")
        );
    }

    #[test]
    fn planner_gates_live_show_duration_encoder_and_disk_space() {
        assert!(matches!(
            plan_make_ready(&sample_input()),
            ReadyPlan::Encode { .. }
        ));

        let mut cached = sample_input();
        cached.already_cached = true;
        assert!(matches!(
            plan_make_ready(&cached),
            ReadyPlan::UseCachedCopy { .. }
        ));

        let mut live = sample_input();
        live.in_live_show = true;
        assert!(matches!(
            plan_make_ready(&live),
            ReadyPlan::WaitForLiveShow {
                message: WAITING_LIVE_MSG,
                ..
            }
        ));

        let mut long = sample_input();
        long.duration_secs = MAX_FILM_DURATION_SECS + 1.0;
        assert_eq!(plan_make_ready(&long), ReadyPlan::SkipTooLong);

        let mut no_ff = sample_input();
        no_ff.ffmpeg_available = false;
        assert_eq!(
            plan_make_ready(&no_ff),
            ReadyPlan::SkipNoEncoder {
                message: FAILED_MSG
            }
        );

        let mut no_space = sample_input();
        no_space.free_disk_bytes = 1_000;
        assert_eq!(
            plan_make_ready(&no_space),
            ReadyPlan::SkipNoDiskSpace {
                message: NO_SPACE_MSG
            }
        );
    }

    #[test]
    fn job_state_pill_pauses_for_live_show_and_playback_uses_copy_when_ready() {
        let mut state = ReadyJobState::Preparing { percent: 60 };
        assert_eq!(state.pill_text().as_deref(), Some("Getting ready 60 %"));

        state.pause_for_live_show();
        assert_eq!(state.pill_text().as_deref(), Some(WAITING_LIVE_MSG));
        state.resume_after_show();
        state.set_progress(100);
        assert_eq!(state.pill_text().as_deref(), Some("Getting ready 100 %"));

        let orig = Path::new("orig.mp4");
        let copy = Path::new("cache/abc.mov");
        assert_eq!(active_playback_path(orig, None), orig);
        assert_eq!(active_playback_path(orig, Some(copy)), copy);
    }

    #[test]
    fn oldest_first_eviction_and_cache_clear_guard_protect_user_files() {
        let entries = [
            CacheEntry {
                digest: "old".to_owned(),
                size_bytes: 6,
                last_used_unix_secs: 10,
            },
            CacheEntry {
                digest: "mid".to_owned(),
                size_bytes: 6,
                last_used_unix_secs: 20,
            },
            CacheEntry {
                digest: "new".to_owned(),
                size_bytes: 6,
                last_used_unix_secs: 30,
            },
        ];
        let plan = plan_evictions(&entries, 20, 8);
        assert!(plan.fits);
        assert_eq!(plan.evict_digests, vec!["old".to_owned()]);
        assert_eq!(plan.bytes_freed, 6);

        let impossible = plan_evictions(&entries, 5, 8);
        assert!(!impossible.fits);

        let cache = Path::new("C:/lumap/ready-cache");
        let user_media = [PathBuf::from("C:/Users/me/Videos")];
        assert!(is_safe_cache_clear_target(cache, true, &user_media));
        assert!(!is_safe_cache_clear_target(cache, false, &user_media));
        assert!(!is_safe_cache_clear_target(
            Path::new("/"),
            true,
            &user_media
        ));
        assert!(!is_safe_cache_clear_target(
            Path::new("C:/Users/me/Videos/sub"),
            true,
            &user_media
        ));
        assert!(!is_safe_cache_clear_target(
            Path::new("C:/lumap/../escape"),
            true,
            &user_media
        ));
    }

    #[test]
    fn usage_label_and_image_sequence_window_match_budgets() {
        let used = (3.2 * 1024.0 * 1024.0 * 1024.0) as u64;
        assert_eq!(
            format_cache_usage(used, DEFAULT_CACHE_LIMIT_BYTES),
            "Films made ready: 3.2 GB of 20 GB"
        );
        let (s, e) =
            select_sequence_window(4 * 1024 * 1024, 2000, 100, IMAGE_SEQ_CACHE_LIMIT_BYTES);
        assert_eq!(e - s, 16);
        assert!(s <= 100 && 100 < e);
        assert_eq!(
            select_sequence_window(4 * 1024 * 1024, 0, 0, IMAGE_SEQ_CACHE_LIMIT_BYTES),
            (0, 0)
        );
    }
}
