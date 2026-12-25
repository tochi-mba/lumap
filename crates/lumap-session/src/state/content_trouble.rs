//! Content that cannot be shown now, for the person at the computer: which, why, and what the
//! wall does meanwhile. The wall itself never says it (see [`lumap_sources::SourceSet::trouble`]):
//! a surface keeps the last good picture of its content, or is not drawn when it has none.
//!
//! Told of here are the files (a film, a photo, a picture sequence) and the Spout senders.
//! Cameras and shared screens say how they are in their own rows.

use super::Editor;
use lumap_core::project::{Source, SourceKind};
use std::time::{Duration, Instant};

/// How long content must have been well before a live show says it is back, so that a file
/// that comes and goes is not said every moment.
const BACK_FOR: Duration = Duration::from_secs(1);

/// One piece of content that cannot be shown now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentTrouble {
    /// The content's id.
    pub id: String,
    /// Why, with the name of the file and not its folders.
    pub why: String,
    /// Its surface still shows its last good picture; without one, nothing is drawn for it.
    pub keeps_last: bool,
    /// lumap looks for it again by itself.
    pub tries_again: bool,
}

impl ContentTrouble {
    /// What the wall does meanwhile and what happens next, as sentences.
    #[must_use]
    pub fn meanwhile(&self) -> String {
        let wall = if self.keeps_last {
            "The wall keeps its last picture."
        } else {
            "The wall shows nothing in its place."
        };
        if self.tries_again {
            format!("{wall} lumap tries again by itself.")
        } else {
            wall.to_string()
        }
    }

    /// All of it, as sentences: which content, why, and what the wall does meanwhile.
    #[must_use]
    pub fn said(&self) -> String {
        format!(
            "No picture for {}: {}. {}",
            self.id,
            self.why.trim_end_matches('.'),
            self.meanwhile()
        )
    }
}

/// What a live show has said of content that cannot be shown: each id, and since when it is
/// well again.
#[derive(Debug, Clone, Default)]
pub(super) struct SaidTrouble(Vec<(String, Option<Instant>)>);

impl Editor {
    /// Why content `source` cannot be shown now, or `None` while it can, or is only starting.
    fn trouble_of(&self, source: &Source) -> Option<ContentTrouble> {
        let path = source.kind.path();
        if path.is_none() && !matches!(source.kind, SourceKind::Spout { .. }) {
            return None;
        }
        let mut why = self.sources.trouble(&source.id)?;
        let keeps_last = self.sources.frame(&source.id).is_some();
        let tries_again = path.map_or(keeps_last, lumap_sources::local_path::is_local);
        if let Some(path) = path.filter(|p| lumap_sources::local_path::is_local(p)) {
            // The name of the file is enough here; its folders are in the Library, and this may
            // reach a phone.
            let whole = lumap_sources::resolve(path, &self.base_dir());
            if let Some(name) = whole.file_name() {
                why = why.replace(&*whole.to_string_lossy(), &name.to_string_lossy());
            }
        }
        Some(ContentTrouble {
            id: source.id.clone(),
            why,
            keeps_last,
            tries_again,
        })
    }

    /// The content of the show that cannot be shown now, in the show's order.
    #[must_use]
    pub fn content_trouble(&self) -> Vec<ContentTrouble> {
        self.project
            .sources
            .iter()
            .filter_map(|s| self.trouble_of(s))
            .collect()
    }

    /// The trouble of content `id`, when it has one.
    #[must_use]
    pub fn trouble_with(&self, id: &str) -> Option<ContentTrouble> {
        self.project.source(id).and_then(|s| self.trouble_of(s))
    }

    /// True when the wall shows content `id`: on a surface, in the ambient scene, or as what a
    /// room view that a surface shows is drawn from.
    fn on_the_wall(&self, id: &str) -> bool {
        let shown = |id: &str| {
            self.project.surfaces.iter().any(|s| s.source == id)
                || self.project.ambient.pieces.iter().any(|p| p.source == id)
        };
        shown(id)
            || self.project.sources.iter().any(
                |s| matches!(&s.kind, SourceKind::RoomView { content } if content == id && shown(&s.id)),
            )
    }

    /// Tells the person running a live show that content of the wall has stopped or could not
    /// be opened, once, where it stays until they close it (with all else that is missing, so
    /// the newest never hides an older one), and in a word when it is back. The wall says
    /// nothing, so this is how they learn of it. While editing, the Library, the canvas and the
    /// status bar say it.
    pub(super) fn watch_content_trouble(&mut self, now: Instant) {
        let mut said = std::mem::take(&mut self.said_trouble.0);
        let trouble = self.content_trouble();
        let live = self.show_mode;
        let fresh = trouble
            .iter()
            .any(|t| said.iter().all(|(id, _)| *id != t.id) && self.on_the_wall(&t.id));
        if live && fresh {
            let all: Vec<String> = trouble
                .iter()
                .filter(|t| self.on_the_wall(&t.id))
                .map(ContentTrouble::said)
                .collect();
            self.problem(all.join("\n"));
        }
        for t in &trouble {
            match said.iter_mut().find(|(id, _)| *id == t.id) {
                Some((_, well)) => *well = None,
                None => said.push((t.id.clone(), None)),
            }
        }
        let mut back = Vec::new();
        said.retain_mut(|(id, well)| {
            if trouble.iter().any(|t| t.id == *id) {
                return true;
            }
            let since = *well.get_or_insert(now);
            if now.saturating_duration_since(since) < BACK_FOR {
                return true;
            }
            if self.on_the_wall(id) {
                back.push(id.clone());
            }
            false
        });
        if live && !back.is_empty() {
            self.status = format!("{} can be shown again.", back.join(", "));
        }
        self.said_trouble.0 = said;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "content_trouble_tests.rs"]
mod tests;
