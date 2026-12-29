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
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    /// Number of connected flat faces found.
    pub flat_faces: usize,
    /// Number of curved / bent parts found.
    pub bent_parts: usize,
    /// Number of connected regions (`>= 3` cells) lumap could not read.
    pub unread_places: usize,
    /// Share of all valid readings (`0.0..=1.0`) lying on some flat plane.
    pub share: f64,
    /// Median plane residual across flat planes in projector pixels (for expert details).
    pub median_error_px: Option<f64>,
    /// Residual error in projector pixels for each flat plane (for expert details).
    pub face_errors_px: Vec<f64>,
}

impl Summary {
    /// Summarizes a computed [`Planes`] result.
    #[must_use]
    pub fn from_planes(planes: &Planes) -> Self {
        let face_errors_px: Vec<f64> = planes
            .face_errors_px()
            .into_iter()
            .map(|(_, e)| e)
            .filter(|e| e.is_finite())
            .collect();
        let mut errs = face_errors_px.clone();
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
            unread_places: planes.unread_places(),
            share: planes.share.clamp(0.0, 1.0),
            median_error_px,
            face_errors_px,
        }
    }

    /// Empty summary used when a scan cannot yield reading-based planes.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            flat_faces: 0,
            bent_parts: 0,
            unread_places: 0,
            share: 0.0,
            median_error_px: None,
            face_errors_px: Vec::new(),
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
        let mut rest = Vec::with_capacity(2);
        if self.bent_parts > 0 {
            rest.push(count(self.bent_parts, "curved thing"));
        }
        if self.unread_places > 0 {
            rest.push(format!(
                "{} lumap could not read",
                count(self.unread_places, "place")
            ));
        }
        match rest.as_slice() {
            [] => format!("Found {faces}"),
            [one] => format!("Found {faces}, {one}"),
            [first, second] => format!("Found {faces}, {first} and {second}"),
            _ => format!("Found {faces}"),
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
            unread_places: 0,
            share: 0.85,
            median_error_px: Some(0.4),
            face_errors_px: vec![0.4],
        };
        assert!(!good.is_fallback());
        assert_eq!(good.headline(), "Found 9 flat faces");

        let mixed = Summary {
            flat_faces: 1,
            bent_parts: 2,
            unread_places: 0,
            share: 0.60,
            median_error_px: Some(0.5),
            face_errors_px: vec![0.5],
        };
        assert!(!mixed.is_fallback());
        assert_eq!(mixed.headline(), "Found 1 flat face, 2 curved things");

        let with_unread = Summary {
            flat_faces: 9,
            bent_parts: 2,
            unread_places: 1,
            share: 0.78,
            median_error_px: Some(0.45),
            face_errors_px: vec![0.35, 0.45, 0.55],
        };
        assert!(!with_unread.is_fallback());
        assert_eq!(
            with_unread.headline(),
            "Found 9 flat faces, 2 curved things and 1 place lumap could not read"
        );

        let unread_only = Summary {
            flat_faces: 4,
            bent_parts: 0,
            unread_places: 2,
            share: 0.72,
            median_error_px: Some(0.4),
            face_errors_px: vec![0.4],
        };
        assert_eq!(
            unread_only.headline(),
            "Found 4 flat faces, 2 places lumap could not read"
        );

        let fallback = Summary {
            flat_faces: 4,
            bent_parts: 1,
            unread_places: 3,
            share: 0.59,
            median_error_px: Some(1.2),
            face_errors_px: vec![1.2],
        };
        assert!(fallback.is_fallback());
        assert_eq!(fallback.headline(), FALLBACK_SENTENCE);
    }
}
