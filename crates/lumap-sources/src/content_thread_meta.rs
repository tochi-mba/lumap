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
    }
}
