//! The content [`SourceSet`] opens on threads of its own while a show runs, or while one opens
//! with a window: films (probed by `ffprobe`), photos and picture sequences (decoded whole).

use crate::local_path::is_local as local;
use crate::source_set::SourceCore;
use crate::{FrameSource, Hold, SourceSet};
use lumap_core::project::SourceKind;
use std::path::Path;

/// True for the content that is slow to open and so opens on a thread: a film, a photo, and a
/// GIF or folder of pictures. Until it arrives its surface keeps what it showed.
pub(crate) fn opens_late(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Video { .. } | SourceKind::Image { .. } | SourceKind::Sequence { .. }
    )
}

impl SourceCore {
    /// Starts opening `kind` on a thread and returns its source at once, or `None` when it is
    /// not content that opens late or its path is not here: then `open_source_with` opens it,
    /// which refuses a path that is not on this computer, or not there, at once.
    pub(crate) fn open_late(
        &self,
        kind: &SourceKind,
        base_dir: &Path,
    ) -> Option<Box<dyn FrameSource>> {
        let path = kind.path().filter(|p| local(p))?;
        let resolved = crate::resolve(path, base_dir);
        let hold = self.picture_hold.clone();
        match kind {
            SourceKind::Video { playback, .. } => {
                Some(Box::new(crate::video::VideoSource::open_background(
                    self.video_tools
                        .clone()
                        .unwrap_or_else(crate::video::Tools::from_env),
                    &resolved,
                    *playback,
                )))
            }
            SourceKind::Image { .. } if resolved.is_file() => Some(Box::new(
                crate::still::StillSource::open_held(&resolved, hold),
            )),
            SourceKind::Sequence { fps, playback, .. } if resolved.exists() => Some(Box::new(
                crate::sequence_late::LateSequence::open(&resolved, *fps, *playback, hold),
            )),
            _ => None,
        }
    }
}

impl SourceSet {
    /// Makes the photos and picture sequences opened from now on wait for `hold` on their
    /// threads before they decode (a test holds one there to see the show open without it).
    pub fn hold_pictures(&mut self, hold: Hold) {
        self.core.picture_hold = Some(hold);
    }
}
