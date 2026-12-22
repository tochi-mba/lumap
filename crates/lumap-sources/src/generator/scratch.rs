//! Buffers a generator draws with, kept between frames so a show does not ask the allocator
//! for a megabyte or two every frame of every lit generator.
//!
//! Each drawing thread keeps one spare of each kind, and two of a frame's bytes, because a
//! scene fitted to its place (`fitted`) is drawn in one and laid into the other. A frame takes
//! the spare (or makes one when there is none) and gives it back when it is done with it; one
//! still held elsewhere (a worker that has not let go yet, a frame still on screen) is simply dropped, and the
//! next frame makes a new one. What is drawn never depends on whether a buffer was reused:
//! every buffer is cleared or wholly overwritten before it is read.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

/// How many frames' bytes a thread keeps.
const SPARE_FRAMES: usize = 2;

thread_local! {
    static LAYER: RefCell<Option<Vec<f64>>> = const { RefCell::new(None) };
    static DOTS: RefCell<Option<Vec<[f64; 3]>>> = const { RefCell::new(None) };
    static RGBA: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
    static MADE: Cell<usize> = const { Cell::new(0) };
}

/// The spare in `slot`, or a new buffer, cleared and then `len` long, every item `fill`.
fn take<T: Copy>(
    slot: &'static std::thread::LocalKey<RefCell<Option<Vec<T>>>>,
    len: usize,
    fill: T,
) -> Vec<T> {
    let mut v = slot.with(|s| s.borrow_mut().take()).unwrap_or_else(|| {
        MADE.with(|m| m.set(m.get() + 1));
        Vec::new()
    });
    v.clear();
    v.resize(len, fill);
    v
}

/// Gives `v` back to `slot`, if nobody else holds it.
fn give<T>(slot: &'static std::thread::LocalKey<RefCell<Option<Vec<T>>>>, v: Arc<Vec<T>>) {
    if let Ok(v) = Arc::try_unwrap(v) {
        slot.with(|s| *s.borrow_mut() = Some(v));
    }
}

/// A layer of one value a pixel, `len` long, every value zero.
pub(super) fn layer(len: usize) -> Vec<f64> {
    take(&LAYER, len, 0.0)
}

/// Gives a layer back once its frame is drawn.
pub(super) fn give_layer(layer: Arc<Vec<f64>>) {
    give(&LAYER, layer);
}

/// A layer of one colour a pixel, `len` long, every colour black.
pub(super) fn dots(len: usize) -> Vec<[f64; 3]> {
    take(&DOTS, len, [0.0; 3])
}

/// Gives a colour layer back once its frame is drawn.
pub(super) fn give_dots(dots: Arc<Vec<[f64; 3]>>) {
    give(&DOTS, dots);
}

/// Bytes for a frame's pixels: a spare, or a new empty buffer. The caller overwrites all of
/// them.
pub(super) fn rgba() -> Vec<u8> {
    RGBA.with(|s| s.borrow_mut().pop()).unwrap_or_else(|| {
        MADE.with(|m| m.set(m.get() + 1));
        Vec::new()
    })
}

/// Offers the bytes of a frame nobody shows any more for the next frame drawn on this thread.
pub(super) fn give_rgba(rgba: Vec<u8>) {
    RGBA.with(|s| {
        let mut spares = s.borrow_mut();
        if spares.len() < SPARE_FRAMES {
            spares.push(rgba);
        }
    });
}

/// How many buffers this thread has had to make rather than reuse.
#[cfg(test)]
pub(super) fn made() -> usize {
    MADE.with(Cell::get)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_buffer_given_back_is_reused_cleared_and_one_still_held_is_not() {
        let first = made();
        let mut l = layer(4);
        l[2] = 7.0;
        let l = Arc::new(l);
        let held = Arc::clone(&l);
        give_layer(l);
        assert_eq!(made(), first + 1);
        // Still held elsewhere, so not taken back: the next layer is new.
        let again = layer(3);
        assert_eq!(made(), first + 2);
        assert_eq!(again, vec![0.0; 3]);
        drop(held);
        give_layer(Arc::new(again));
        let reused = layer(6);
        assert_eq!(made(), first + 2, "reused");
        assert_eq!(reused, vec![0.0; 6], "and cleared");

        let mut d = dots(2);
        d[0] = [1.0; 3];
        give_dots(Arc::new(d));
        assert_eq!(dots(2), vec![[0.0; 3]; 2]);
        assert_eq!(made(), first + 3);

        give_rgba(vec![9; 8]);
        assert_eq!(rgba().len(), 8, "the caller overwrites it");
        assert_eq!(made(), first + 3);
        assert!(rgba().is_empty());
        assert_eq!(made(), first + 4);
    }
}
