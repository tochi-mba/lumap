//! Opening a show without stopping the window. A film is probed with `ffprobe`, and a picture,
//! a GIF or a folder of pictures decoded, on a thread of its own, so the show appears at once:
//! their surfaces stay empty until each arrives, then fill in. What fails to arrive is said in
//! the status line when it does.
//!
//! The consent gate and the local-path rule still come first: the gate has run on the project
//! before [`Editor::open_content_as`] is called, and the set refuses a path that is not on this
//! computer before it starts any thread for it.

use super::{editor_ops, Editor};
use lumap_core::project::{Project, SourceKind};
use lumap_core::words::count;
use lumap_sources::live_input::camera::CameraBackend;
use lumap_sources::SourceSet;
use std::path::Path;
use std::sync::Arc;

/// How a show's content is opened.
#[derive(Debug, Clone, Default)]
pub(crate) enum Opening {
    /// All of it before the editor exists: a new show, a show made in code, a test that looks
    /// at a picture straight away.
    #[default]
    Now,
    /// Films and pictures on threads of their own, so the window never waits for them; with
    /// the ffmpeg tools to probe and decode films with (`None`: the ones lumap finds), and what
    /// each picture waits for before it decodes (`None`: nothing; a test holds one there).
    Later(
        Option<lumap_sources::video::Tools>,
        Option<lumap_sources::Hold>,
    ),
}

/// The films and pictures of a show just opened that have not arrived yet.
#[derive(Debug, Clone, Default)]
pub struct Arriving {
    ids: Vec<String>,
}

impl Arriving {
    /// The sources still on their way.
    #[must_use]
    pub fn ids(&self) -> &[String] {
        &self.ids
    }
}

/// True for the content that is slow to open: a film (probed by `ffprobe`), a picture and a GIF
/// or folder of pictures (decoded whole). Each always leaves [`Arriving`]: with its first
/// picture, or with the reason it failed. One refused at once is never in it.
fn opens_late(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Video { .. } | SourceKind::Image { .. } | SourceKind::Sequence { .. }
    )
}

impl Editor {
    /// Opens a project's content as `opening` says, and says for the status bar how that went.
    pub(super) fn open_content_as(
        project: &Project,
        base: &Path,
        cameras: &Arc<dyn CameraBackend>,
        opening: Opening,
    ) -> (SourceSet, String, Arriving) {
        let Opening::Later(tools, hold) = opening else {
            let (sources, status) = Self::open_content(project, base, cameras);
            return (sources, status, Arriving::default());
        };
        let (mut sources, _) = SourceSet::open_with(&Project::default(), base, cameras);
        if let Some(tools) = tools {
            sources.use_video_tools(tools);
        }
        if let Some(hold) = hold {
            sources.hold_pictures(hold);
        }
        // With no content thread yet, the set opens films and pictures in the background, the
        // way it does for one added to a running show.
        let errors = sources.reload_diff(project, base, cameras);
        // What was refused is said below, with the opening, and is not waited for.
        let ids = project
            .sources
            .iter()
            .filter(|s| opens_late(&s.kind) && sources.buffer_error(&s.id).is_none())
            .map(|s| s.id.clone())
            .collect();
        sources.poll();
        let status = if errors.is_empty() {
            String::from("ready")
        } else {
            editor_ops::failed_to_open(&errors)
        };
        (sources, status, Arriving { ids })
    }

    /// Looks at the films and pictures still arriving: each one with a picture is done, and
    /// each one that failed is said in the status line, the way a failure on opening is.
    pub(super) fn settle_arriving(&mut self) {
        if self.arriving.ids.is_empty() {
            return;
        }
        let mut failed = 0;
        let project = &self.project;
        let sources = &self.sources;
        self.arriving.ids.retain(|id| {
            if !project.sources.iter().any(|s| &s.id == id) {
                return false;
            }
            if sources.buffer_error(id).is_some() {
                failed += 1;
                return false;
            }
            sources.frame(id).is_none()
        });
        if failed > 0 {
            // Said after what the status line already says (the setlist's next show playing,
            // lumap coming back after a lost device), never instead of it.
            let late = format!("{} of content failed to open.", count(failed, "piece"));
            self.status = match self.status.trim_end() {
                "" | "ready" => late,
                said if said.ends_with(['.', '!', '?']) => format!("{said} {late}"),
                said => format!("{said}. {late}"),
            };
        }
    }

    /// Draws only the films and pictures still arriving and looks at them again (see
    /// [`Editor::arriving`]): for a show opened ahead, whose window is not drawn yet, such as the
    /// setlist's next show while the last one stays on the wall.
    pub fn poll_arriving(&mut self) {
        if self.arriving.ids.is_empty() {
            return;
        }
        self.sources.enable_content_thread();
        let ids = &self.arriving.ids;
        self.sources.poll_shown(|id| ids.iter().any(|a| a == id));
        self.settle_arriving();
    }
}

#[cfg(test)]
#[path = "open_later_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "open_later_gif_tests.rs"]
mod gif_tests;
