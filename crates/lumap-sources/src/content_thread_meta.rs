//! Per-source metadata snapshot mirrored across `lumap-content`.

use super::MirrorState;
use crate::{FrameSource, Standby};

pub(super) struct SourceMeta {
    is_live: bool,
    behind: f64,
    standby: Option<Standby>,
    playhead: Option<(f64, Option<f64>)>,
    outside_peak: Option<f32>,
    buffering: bool,
    err: Option<String>,
    cut_short: Option<String>,
}

impl SourceMeta {
    pub(super) fn of(src: &dyn FrameSource) -> Self {
        Self {
            is_live: src.is_live(),
            behind: src.behind(),
            standby: src.standby(),
            playhead: src.playhead(),
            outside_peak: src.outside_peak(),
            buffering: src.is_buffering(),
            err: src.buffer_error().map(ToString::to_string),
            cut_short: src.cut_short().map(ToString::to_string),
        }
    }

    pub(super) fn record_into(&self, state: &mut MirrorState, id: &str) {
        state.known_ids.insert(id.to_string());
        if self.is_live {
            state.live_ids.insert(id.to_string());
        }
        if self.behind > 0.0 {
            state.behind_map.insert(id.to_string(), self.behind);
        }
        if let Some(st) = &self.standby {
            state.standby_map.insert(id.to_string(), st.clone());
        }
        if let Some(ph) = self.playhead {
            state.playhead_map.insert(id.to_string(), ph);
        }
        if let Some(pk) = self.outside_peak {
            state.outside_peak_val = Some(state.outside_peak_val.map_or(pk, |cur| cur.max(pk)));
        }
        if self.buffering {
            state.buffering_ids.insert(id.to_string());
        }
        if let Some(err) = &self.err {
            state.error_map.insert(id.to_string(), err.clone());
        }
        if let Some(said) = &self.cut_short {
            state.cut_short_map.insert(id.to_string(), said.clone());
        }
    }
}

impl super::ContentMirror {
    /// Jobs handed to the workers and not done yet.
    pub(crate) fn in_flight(&self) -> usize {
        self.shared
            .in_flight_count
            .load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl crate::SourceSet {
    /// How many sources the content thread is drawing right now, off the frame loop: its
    /// queue depth (0 when sources are drawn on the frame loop).
    #[must_use]
    pub fn content_in_flight(&self) -> usize {
        self.content
            .as_ref()
            .map_or(0, super::ContentMirror::in_flight)
    }
}
