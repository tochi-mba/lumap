//! Non-blocking buffering, error, and pre-warm queries on [`SourceSet`] for A/V sync.

use crate::SourceSet;
use std::sync::Arc;

impl SourceSet {
    /// Sets the mesh a room view draws through on output `output`.
    pub fn set_room_mesh(&mut self, output: &str, mesh: Option<Arc<lumap_core::warp::WarpMesh>>) {
        if let Some(m) = mesh {
            self.room_meshes.insert(output.to_string(), m);
        } else {
            self.room_meshes.remove(output);
        }
    }

    /// The mesh a room view draws through on output `output`, once its scan is in.
    pub fn room_mesh(&self, output: &str) -> Option<&Arc<lumap_core::warp::WarpMesh>> {
        self.room_meshes.get(output)
    }

    /// Opens the films added from now on with `tools` instead of the ffmpeg lumap finds (a test
    /// gives it a stand-in that is slow or fails).
    pub fn use_video_tools(&mut self, tools: crate::video::Tools) {
        self.core.video_tools = Some(tools);
    }

    /// True when source `id` is actively trying to play but does not have its current frame ready.
    #[must_use]
    pub fn is_buffering(&self, id: &str) -> bool {
        if let Some(c) = &self.content {
            c.state.buffering_ids.contains(id)
        } else {
            self.core.sources.get(id).is_some_and(|s| s.is_buffering())
        }
    }

    /// Fatal playback or probe error message for source `id`, if it failed permanently.
    #[must_use]
    pub fn buffer_error(&self, id: &str) -> Option<String> {
        if let Some(c) = &self.content {
            c.state.error_map.get(id).cloned()
        } else {
            self.core
                .sources
                .get(id)
                .and_then(|s| s.buffer_error().map(ToString::to_string))
        }
    }

    /// How the picture of source `id` differs from its file, in words for the person at the
    /// computer (see [`crate::FrameSource::picture_note`]).
    #[must_use]
    pub fn picture_note(&self, id: &str) -> Option<String> {
        if let Some(c) = &self.content {
            c.state.note_map.get(id).cloned()
        } else {
            self.core
                .sources
                .get(id)
                .and_then(|s| s.picture_note().map(ToString::to_string))
        }
    }

    /// Among `ids`, returns those currently buffering (sorted for deterministic UI messages).
    #[must_use]
    pub fn buffering_among(&self, ids: &[String]) -> Vec<String> {
        let mut out: Vec<String> = ids
            .iter()
            .filter(|id| self.is_buffering(id))
            .cloned()
            .collect();
        out.sort();
        out
    }

    /// True when every source in `ids` is either ready or already failed (none still buffering).
    #[must_use]
    pub fn all_ready(&self, ids: &[String]) -> bool {
        ids.iter().all(|id| !self.is_buffering(id))
    }

    /// Returns `(id, error_message)` for any source in `ids` that reported a fatal playback error.
    #[must_use]
    pub fn failed_among(&self, ids: &[String]) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = ids
            .iter()
            .filter_map(|id| self.buffer_error(id).map(|e| (id.clone(), e)))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Returns true when source `id` is a live video/media file source that can stall/buffer.
    #[must_use]
    pub fn is_video_source(&self, id: &str) -> bool {
        matches!(
            self.core.opened_kinds.get(id),
            Some(lumap_core::project::SourceKind::Video { .. })
        )
    }

    /// Non-blocking pre-warm cue seek for video sources in `ids` to `target_pos` seconds.
    pub fn prewarm_sources(&mut self, ids: &[String], target_pos: f64) {
        let target = if target_pos.is_finite() {
            target_pos.max(0.0)
        } else {
            0.0
        };
        for id in ids {
            if self.is_video_source(id) {
                let _ = self.seek(id, target);
            }
        }
    }
}
