//! Wiping painted canvases, and bringing back what a wipe took off, from anywhere in the app: a
//! button, OSC, MIDI or a closed fist only turns a counter, and each canvas's own thread does it
//! with its next picture.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// Paint canvases cleared from OSC, MIDI, a gesture or a button, by source id.
fn clear_counters() -> &'static Mutex<HashMap<String, Arc<AtomicU64>>> {
    static COUNTERS: OnceLock<Mutex<HashMap<String, Arc<AtomicU64>>>> = OnceLock::new();
    COUNTERS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn counter(id: &str) -> Arc<AtomicU64> {
    let mut map = clear_counters()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    Arc::clone(map.entry(id.to_string()).or_default())
}

/// Clears a paint source's strokes (`/paint/<id>/clear`). False when no such paint is running.
pub fn clear_paint(id: &str) -> bool {
    let map = clear_counters()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    match map.get(id) {
        Some(c) => {
            c.fetch_add(1, Ordering::Relaxed);
            true
        }
        None => false,
    }
}

/// The counter that says which wipe of paint `id` was undone. No source has a line break in
/// its id, so it is nobody else's.
fn brought_back(id: &str) -> Arc<AtomicU64> {
    counter(&format!("{id}\nback"))
}

/// The number of strokes on paint `id`, as its thread said last.
fn strokes(id: &str) -> Arc<AtomicU64> {
    counter(&format!("{id}\nstrokes"))
}

/// Whether anything is painted on `id`.
pub fn has_paint(id: &str) -> bool {
    strokes(id).load(Ordering::Relaxed) > 0
}

/// Says that `id` has `count` strokes on it, as the thread that draws it does.
pub fn note_strokes(id: &str, count: usize) {
    let count = u64::try_from(count).unwrap_or(u64::MAX);
    strokes(id).store(count, Ordering::Relaxed);
}

/// What the thread that draws a canvas reads of it, and says of it.
pub(super) struct Wipes {
    id: String,
    wiped: Arc<AtomicU64>,
    back: Arc<AtomicU64>,
}

impl Wipes {
    pub(super) fn of(id: &str) -> Self {
        Self {
            id: id.to_string(),
            wiped: counter(id),
            back: brought_back(id),
        }
    }

    /// How often it was wiped, and which of those wipes was undone last.
    pub(super) fn now(&self) -> (u64, u64) {
        let back = self.back.load(Ordering::Relaxed);
        (self.wiped.load(Ordering::Relaxed), back)
    }

    /// Says how many strokes are on it.
    pub(super) fn drawn(&self, count: usize) {
        note_strokes(&self.id, count);
    }
}

/// Puts back what the last [`clear_paint`] took off a paint source.
pub fn bring_paint_back(id: &str) {
    let wipes = counter(id).load(Ordering::Relaxed);
    brought_back(id).store(wipes, Ordering::Relaxed);
}
