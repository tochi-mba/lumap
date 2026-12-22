//! The content [`SourceSet`] opens on threads of its own while a show runs, or while one opens
//! with a window: films (probed by `ffprobe`), photos and picture sequences (decoded whole).

use crate::ambient_post;
use crate::local_path::is_local as local;
use crate::mend::{Mending, Opener, Refused};
use crate::source_set::SourceCore;
use crate::{Frame, FrameSource, Hold, SourceError, SourceSet, Standby};
use lumap_core::project::{Source, SourceKind};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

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
        source: &Source,
        base_dir: &Path,
    ) -> Option<Box<dyn FrameSource>> {
        let opener = self.opener(source, base_dir)?;
        let here = match source.kind {
            SourceKind::Image { .. } => opener.path.is_file(),
            SourceKind::Sequence { .. } => opener.path.exists(),
            _ => true,
        };
        here.then(|| opener.open(&source.kind)).flatten()
    }

    /// How `source` is opened on a thread; `None` for content with no file on this computer.
    fn opener(&self, source: &Source, base_dir: &Path) -> Option<Opener> {
        let path = source.kind.path().filter(|p| local(p))?;
        Some(Opener {
            id: source.id.clone(),
            path: crate::resolve(path, base_dir),
            tools: self.video_tools.clone(),
            hold: self.picture_hold.clone(),
        })
    }

    /// `opened`, the content of `source`, looked after when it plays a file, so that it comes
    /// back by itself after a failure (see [`crate::mend`]).
    pub(crate) fn mending(
        &self,
        opened: Box<dyn FrameSource>,
        source: &Source,
        base_dir: &Path,
    ) -> Box<dyn FrameSource> {
        match self.opener(source, base_dir) {
            Some(opener) => Box::new(Mending::new(opened, source.kind.clone(), opener)),
            None => opened,
        }
    }

    /// What stands in for `source`, refused with `error`: no picture, the reason, and for a
    /// file on this computer a look now and then whether it can be shown after all.
    pub(crate) fn refused(
        &self,
        error: &SourceError,
        source: &Source,
        base_dir: &Path,
    ) -> Box<dyn FrameSource> {
        match self.opener(source, base_dir) {
            Some(opener) => Box::new(Mending::refused(error, source.kind.clone(), opener)),
            None => Box::new(Refused(error.to_string())),
        }
    }

    /// Forgets the pictures in `cache` that another room light changes, which are drawn again,
    /// but not the last good picture of content that cannot be shown, which would not come back,
    /// or of content that is being asked for its next one on another thread.
    pub(crate) fn forget_pictures(&self, cache: &mut HashMap<String, Arc<Frame>>) {
        cache.retain(|id, _| {
            let same_in_any_light = self
                .opened_kinds
                .get(id)
                .is_some_and(|kind| !ambient_post::changes_with_the_light(kind));
            same_in_any_light
                || self
                    .sources
                    .get(id)
                    .is_none_or(|s| s.buffer_error().is_some())
        });
    }
}

impl SourceSet {
    /// Why source `id` cannot show its picture now, in words for a person: a file that is
    /// missing or will not open, a film that stopped, a camera or a Spout sender that went away.
    /// Its surface keeps the last good picture ([`SourceSet::frame`]), or is not drawn when
    /// there is none; the wall itself never says it. `None` while it plays, and while it is
    /// only starting.
    #[must_use]
    pub fn trouble(&self, id: &str) -> Option<String> {
        self.buffer_error(id).or_else(|| match self.standby(id) {
            Some(Standby::Retrying(why)) => Some(why),
            _ => None,
        })
    }

    /// What to tell of film `id` whose file was cut off, so that it ends too soon (see
    /// [`FrameSource::cut_short`]). It is shown as far as it goes, so it is not in trouble.
    #[must_use]
    pub fn cut_short(&self, id: &str) -> Option<String> {
        if let Some(c) = &self.content {
            c.state.cut_short_map.get(id).cloned()
        } else {
            let source = self.core.sources.get(id)?;
            source.cut_short().map(ToString::to_string)
        }
    }

    /// Makes the photos and picture sequences opened from now on wait for `hold` on their
    /// threads before they decode (a test holds one there to see the show open without it).
    pub fn hold_pictures(&mut self, hold: Hold) {
        self.core.picture_hold = Some(hold);
    }
}
