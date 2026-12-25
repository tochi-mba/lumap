//! Playing a folder of frames: a few decoded ahead of the playhead, the rest on the disk.

use super::{decode_folder_frames, files, load_oriented_frame, sanitize_fps, scan_folder};
use crate::video::retry::Retry;
use crate::{Frame, SourceError};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;

pub(super) struct FolderStream {
    pub(super) files: Vec<PathBuf>,
    fps: f64,
    pub(super) duration: f64,
    cache: BTreeMap<usize, Arc<Frame>>,
    pub(super) cache_bytes: usize,
    budget_bytes: usize,
    last_frame: Option<Arc<Frame>>,
    req_tx: Sender<(usize, PathBuf)>,
    res_rx: Receiver<(usize, Result<Arc<Frame>, SourceError>)>,
    in_flight: VecDeque<usize>,
    /// Frames that would not open, each with when it is tried again: the frame before stays
    /// on show meanwhile.
    bad: BTreeMap<usize, Retry>,
    /// What the times in `bad` count from.
    born: Instant,
    /// The picture that last would not open, how many have not in a row, and why.
    pub(super) lost: (Option<usize>, u32, String),
}

/// How many pictures in a row a folder may fail to give before it counts as gone: a third of a
/// second at 30 a second. One bad picture among good ones is only passed over.
pub(super) const LOST_PICTURES: u32 = 10;

impl FolderStream {
    pub(super) fn open(dir: &Path, fps: f64, budget_bytes: usize) -> Result<Self, SourceError> {
        let files = scan_folder(dir)?;
        let fps = sanitize_fps(fps);
        let duration = files.len() as f64 / fps;
        let budget_bytes = budget_bytes.max(1);
        let first = Arc::new(load_oriented_frame(&files[0])?);
        let frame_bytes = first.rgba.len().max(1);
        let initial_count = (budget_bytes / frame_bytes).clamp(1, files.len());
        let mut cache = BTreeMap::new();
        let mut cache_bytes = first.rgba.len();
        cache.insert(0, Arc::clone(&first));
        if initial_count > 1 {
            match decode_folder_frames(&files[1..initial_count]) {
                Ok(rest) => {
                    for (offset, frame) in rest.into_iter().enumerate() {
                        cache_bytes += frame.rgba.len();
                        cache.insert(offset + 1, frame);
                    }
                }
                // One of them is still being copied: the folder plays, and that frame is held
                // over until it is all there. The others are read as their turn comes.
                Err(SourceError::Image(path, why)) if why == files::HALF_COPIED => {
                    log::warn!("{}: {why}", path.display());
                }
                Err(e) => return Err(e),
            }
        }
        let (req_tx, req_rx) = mpsc::channel::<(usize, PathBuf)>();
        let (res_tx, res_rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("lumap-seq-prefetch".into())
            .spawn(move || {
                while let Ok((idx, path)) = req_rx.recv() {
                    let res = load_oriented_frame(&path).map(Arc::new);
                    if res_tx.send((idx, res)).is_err() {
                        break;
                    }
                }
            });
        Ok(Self {
            files,
            fps,
            duration,
            cache,
            cache_bytes,
            budget_bytes,
            last_frame: Some(first),
            req_tx,
            res_rx,
            in_flight: VecDeque::new(),
            bad: BTreeMap::new(),
            born: Instant::now(),
            lost: (None, 0, String::new()),
        })
    }

    fn drain_prefetched(&mut self) {
        while let Ok((idx, res)) = self.res_rx.try_recv() {
            self.in_flight.retain(|&i| i != idx);
            self.take(idx, res);
        }
    }

    /// Keeps frame `idx`, or notes that it would not open and when to try it again.
    fn take(&mut self, idx: usize, read: Result<Arc<Frame>, SourceError>) {
        match read {
            Ok(frame) => {
                self.bad.remove(&idx);
                self.cache_bytes += frame.rgba.len();
                if let Some(old) = self.cache.insert(idx, frame) {
                    self.cache_bytes = self.cache_bytes.saturating_sub(old.rgba.len());
                }
            }
            Err(e) => {
                let now = self.born.elapsed().as_secs_f64();
                let retry = self.bad.entry(idx).or_default();
                if retry.failed(now) == 1 {
                    log::warn!("{e}; the frame before it stays on show");
                }
            }
        }
    }

    /// True while frame `idx` waits to be tried again.
    fn waits(&self, idx: usize) -> bool {
        self.bad
            .get(&idx)
            .is_some_and(|r| !r.is_due(self.born.elapsed().as_secs_f64()))
    }

    fn evict_behind(&mut self, idx: usize, looping: bool) {
        if self.cache.len() <= 1 {
            return;
        }
        let keep_window = self.files.len().min(
            (self.budget_bytes
                / self
                    .cache
                    .values()
                    .next()
                    .map_or(1, |f| f.rgba.len().max(1)))
            .max(1),
        );
        let in_window = |k: usize| {
            let dist = if k >= idx {
                k - idx
            } else if looping {
                self.files.len() - idx + k
            } else {
                usize::MAX
            };
            dist < keep_window
        };
        let drop_keys: Vec<usize> = self
            .cache
            .keys()
            .copied()
            .filter(|&k| !in_window(k))
            .collect();
        for k in drop_keys {
            if let Some(old) = self.cache.remove(&k) {
                self.cache_bytes = self.cache_bytes.saturating_sub(old.rgba.len());
            }
        }
    }

    fn queue_ahead(&mut self, idx: usize, looping: bool) {
        let avg_bytes = self
            .cache
            .values()
            .next()
            .map_or(1, |f| f.rgba.len().max(1));
        let mut projected = self.cache_bytes + self.in_flight.len() * avg_bytes;
        let max_ahead = self.files.len();
        for step in 1..max_ahead {
            if projected + avg_bytes > self.budget_bytes {
                break;
            }
            let next = if looping {
                (idx + step) % self.files.len()
            } else if idx + step < self.files.len() {
                idx + step
            } else {
                break;
            };
            if self.cache.contains_key(&next) || self.in_flight.contains(&next) || self.waits(next)
            {
                continue;
            }
            if self.req_tx.send((next, self.files[next].clone())).is_ok() {
                self.in_flight.push_back(next);
                projected += avg_bytes;
            }
        }
    }

    pub(super) fn frame_at(&mut self, position: f64, looping: bool) -> Option<Arc<Frame>> {
        self.drain_prefetched();
        let idx = ((position * self.fps).floor() as usize).min(self.files.len() - 1);
        self.evict_behind(idx, looping);
        if !self.cache.contains_key(&idx) && !self.waits(idx) {
            let read = load_oriented_frame(&self.files[idx]).map(Arc::new);
            if let Err(e) = &read {
                if self.lost.0 != Some(idx) {
                    self.lost = (Some(idx), self.lost.1 + 1, e.to_string());
                }
            }
            self.take(idx, read);
        }
        self.queue_ahead(idx, looping);
        if let Some(f) = self.cache.get(&idx) {
            self.last_frame = Some(Arc::clone(f));
            self.lost.0 = None;
            self.lost.1 = 0;
        }
        self.last_frame.clone()
    }

    pub(super) fn set_fps(&mut self, fps: f64) {
        self.fps = sanitize_fps(fps);
        self.duration = self.files.len() as f64 / self.fps;
    }
}
