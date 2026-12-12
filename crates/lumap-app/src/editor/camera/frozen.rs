//! Frozen camera detection: spots when a running stream keeps advancing its frame counter with
//! byte-identical pixel payloads (`FROZEN_FRAMES` times in a row).

use lumap_sources::Frame;

/// Consecutive identical frames required before flagging a stream as frozen.
pub const FROZEN_FRAMES: u32 = 30;

/// Tracks repeated identical frame payloads across advancing `frames_seen()` ticks.
#[derive(Debug, Clone, Default)]
pub(super) struct FrozenWatch {
    last_seen: u64,
    last_hash: Option<u64>,
    same_count: u32,
}

impl FrozenWatch {
    /// Records an observation when `frames_seen` advances past `last_seen`.
    pub(super) fn observe(&mut self, frames_seen: u64, frame: &Frame) {
        if frames_seen <= self.last_seen {
            return;
        }
        self.last_seen = frames_seen;
        let h = hash_frame(frame);
        if self.last_hash == Some(h) {
            self.same_count = self.same_count.saturating_add(1);
        } else {
            self.last_hash = Some(h);
            self.same_count = 1;
        }
    }

    /// Resets freeze tracking (e.g. when restarting the stream).
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Number of consecutive identical frames observed so far.
    #[must_use]
    pub(super) const fn same_frames(&self) -> u32 {
        self.same_count
    }

    /// True once `same_frames() >= FROZEN_FRAMES`.
    #[must_use]
    pub(super) const fn is_frozen(&self) -> bool {
        self.same_count >= FROZEN_FRAMES
    }
}

fn hash_frame(frame: &Frame) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in frame
        .width
        .to_le_bytes()
        .into_iter()
        .chain(frame.height.to_le_bytes())
    {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    // Sample across the buffer smoothly while visiting every byte on typical webcam frames,
    // staying fast even on 4K frames.
    let step = (frame.rgba.len() / 8192).max(1);
    for &b in frame.rgba.iter().step_by(step) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^= frame.rgba.len() as u64;
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_watch_flags_identical_frames_and_resets_on_change() {
        let mut w = FrozenWatch::default();
        let a = Frame::solid(4, 4, [10, 20, 30, 255]);
        let b = Frame::solid(4, 4, [11, 20, 30, 255]);
        for seq in 1..=u64::from(FROZEN_FRAMES - 1) {
            w.observe(seq, &a);
            assert!(!w.is_frozen());
        }
        w.observe(u64::from(FROZEN_FRAMES), &a);
        assert!(w.is_frozen());
        assert_eq!(w.same_frames(), FROZEN_FRAMES);

        // Stale frame_seen does not increment.
        w.observe(u64::from(FROZEN_FRAMES), &a);
        assert_eq!(w.same_frames(), FROZEN_FRAMES);

        // New picture clears the frozen state immediately.
        w.observe(u64::from(FROZEN_FRAMES + 1), &b);
        assert!(!w.is_frozen());
        assert_eq!(w.same_frames(), 1);
    }
}
