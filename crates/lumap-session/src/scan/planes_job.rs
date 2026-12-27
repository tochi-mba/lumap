//! Non-blocking background worker computing reading-based flat-face summaries for a finished scan.

use super::ScanData;
use lumap_core::words::count;
use lumap_vision::facets::Planes;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

/// Below this share of readings on flat planes, fall back to the colour-based surface finder.
pub const FALLBACK_SHARE: f64 = 0.60;

/// Plain fallback message shown when reading-based planes cover less than [`FALLBACK_SHARE`].
pub const FALLBACK_SENTENCE: &str =
    "lumap could not find the flat faces in this scan, so it shows \
                                     what it found by colour. A scan with less daylight usually \
                                     helps.";

/// Summary of the reading-based [`Planes`] found for one scan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Summary {
    /// Number of connected flat faces found.
    pub flat_faces: usize,
    /// Number of curved / bent parts found.
    pub bent_parts: usize,
    /// Share of all valid readings (`0.0..=1.0`) lying on some flat plane.
    pub share: f64,
    /// Median plane residual across flat planes in projector pixels (for expert details).
    pub median_error_px: Option<f64>,
}

impl Summary {
    /// Summarizes a computed [`Planes`] result.
    #[must_use]
    pub fn from_planes(planes: &Planes) -> Self {
        let mut errs: Vec<f64> = planes
            .flat
            .iter()
            .map(|p| p.error_px)
            .filter(|e| e.is_finite())
            .collect();
        errs.sort_by(f64::total_cmp);
        let median_error_px = if errs.is_empty() {
            None
        } else {
            let mid = errs.len() / 2;
            Some(if errs.len().is_multiple_of(2) {
                0.5 * (errs[mid - 1] + errs[mid])
            } else {
                errs[mid]
            })
        };
        Self {
            flat_faces: planes.faces.len(),
            bent_parts: planes.bent.len(),
            share: planes.share.clamp(0.0, 1.0),
            median_error_px,
        }
    }

    /// Empty summary used when a scan cannot yield reading-based planes.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            flat_faces: 0,
            bent_parts: 0,
            share: 0.0,
            median_error_px: None,
        }
    }

    /// Whether the scan fell below [`FALLBACK_SHARE`] and should keep the colour finder.
    #[must_use]
    pub fn is_fallback(&self) -> bool {
        self.flat_faces == 0 || self.share < FALLBACK_SHARE
    }

    /// Plain-English headline for the finished scan sheet.
    #[must_use]
    pub fn headline(&self) -> String {
        if self.is_fallback() {
            return FALLBACK_SENTENCE.to_string();
        }
        let faces = count(self.flat_faces, "flat face");
        if self.bent_parts == 0 {
            format!("Found {faces}")
        } else {
            let bent = count(self.bent_parts, "curved thing");
            format!("Found {faces}, {bent}")
        }
    }
}

/// Cached background job computing [`Summary`] for whichever scan is currently open.
#[derive(Debug, Default)]
pub struct Job {
    key: Option<usize>,
    rx: Option<Receiver<Summary>>,
    result: Option<Summary>,
}

impl Job {
    /// Polls the background job for `scan` (identified by `key`), spawning it once if needed.
    /// Returns `Some(&Summary)` once ready; returns `None` while still computing on the worker.
    pub fn poll(&mut self, key: usize, scan: &Arc<ScanData>) -> Option<&Summary> {
        if self.key != Some(key) {
            self.key = Some(key);
            self.result = None;
            self.rx = Some(spawn(Arc::clone(scan)));
        }
        if let Some(rx) = self.rx.as_ref() {
            match rx.try_recv() {
                Ok(summary) => {
                    self.result = Some(summary);
                    self.rx = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.result = Some(Summary::empty());
                    self.rx = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        self.result.as_ref()
    }

    /// Cached summary for `key`, if already finished.
    #[must_use]
    pub fn cached(&self, key: usize) -> Option<&Summary> {
        (self.key == Some(key))
            .then_some(self.result.as_ref())
            .flatten()
    }

    /// Clears any cached result and drops any active receiver.
    pub fn clear(&mut self) {
        self.key = None;
        self.rx = None;
        self.result = None;
    }
}

fn spawn(scan: Arc<ScanData>) -> Receiver<Summary> {
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("lumap-planes".into())
        .spawn(move || {
            let lens = scan.lens();
            let rule = scan.rule();
            let summary = Planes::find(&scan.corr, lens.as_ref(), rule)
                .map_or_else(Summary::empty, |p| Summary::from_planes(&p));
            let _ = tx.send(summary);
        });
    if spawned.is_err() {
        let (_, closed) = mpsc::channel();
        return closed;
    }
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headline_reports_counts_and_fallback_plainly() {
        let good = Summary {
            flat_faces: 9,
            bent_parts: 0,
            share: 0.85,
            median_error_px: Some(0.4),
        };
        assert!(!good.is_fallback());
        assert_eq!(good.headline(), "Found 9 flat faces");

        let mixed = Summary {
            flat_faces: 1,
            bent_parts: 2,
            share: 0.60,
            median_error_px: Some(0.5),
        };
        assert!(!mixed.is_fallback());
        assert_eq!(mixed.headline(), "Found 1 flat face, 2 curved things");

        let fallback = Summary {
            flat_faces: 4,
            bent_parts: 1,
            share: 0.59,
            median_error_px: Some(1.2),
        };
        assert!(fallback.is_fallback());
        assert_eq!(fallback.headline(), FALLBACK_SENTENCE);
    }
}
