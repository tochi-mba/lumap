//! *Take it off again* for one cast: exactly the one that was asked for, whatever else was
//! changed in lumap meanwhile. A wall that changed since the cast is left as it is, and the
//! phone is told so, because taking the cast off could undo somebody's later work there.

use super::{with_cast, with_cast_mut, CastSessionStore, TemporaryCastEntry};
use crate::state::Editor;
use lumap_core::project::{Piece, Project, Source};

/// How many of the newest casts keep what taking them off again needs. A phone offers it for
/// five seconds; more than this many casts in five seconds is never a person.
const TAKE_BACK_KEPT: usize = 16;

/// What the phone is told when the wall the cast went to is not as the cast left it.
pub(super) const CHANGED_SINCE: &str = "That wall was changed after this was sent, so nothing was \
taken off. To take it off, open On the walls.";
/// What the phone is told when there is nothing of the cast on a wall.
pub(super) const NOT_UP: &str = "It is not on a wall now, so nothing was changed.";
/// What the phone is told for a cast so old that what it changed is no longer kept.
const TOO_OLD: &str = "It was sent too long ago to undo. To take it off, open On the walls.";

/// What one cast did to the room: the pieces before it and as it left them.
#[derive(Debug, Clone)]
pub(super) struct CastChange {
    before: Vec<Piece>,
    after: Vec<Piece>,
    /// The scene was already on, so taking the cast off leaves it on.
    was_on: bool,
    /// What the cast shows, as it was put up.
    shows: Option<Source>,
}

impl CastChange {
    /// What changed from `before` (and `was_on`) to `now`, where the piece `placed` was put up.
    pub(super) fn made(before: Vec<Piece>, was_on: bool, now: &Project, placed: &str) -> Self {
        Self {
            before,
            after: now.ambient.pieces.clone(),
            was_on,
            shows: shown_by(now, placed),
        }
    }

    /// Whether the cast added or changed the piece `id`.
    fn touched(&self, id: &str) -> bool {
        let find = |pieces: &[Piece]| pieces.iter().position(|p| p.id == id);
        match (find(&self.before), find(&self.after)) {
            (Some(b), Some(a)) => self.before[b] != self.after[a],
            (None, None) => false,
            _ => true,
        }
    }

    /// Whether `surface`, and every piece the cast touched, is as the cast left it.
    fn stands(&self, now: &Project, placed: &str, surface: &str) -> bool {
        let part = |pieces: &[Piece]| -> Vec<Piece> {
            pieces
                .iter()
                .filter(|p| p.surface == surface || self.touched(&p.id))
                .cloned()
                .collect()
        };
        part(&self.after) == part(&now.ambient.pieces) && shown_by(now, placed) == self.shows
    }

    /// Puts back what the cast changed, and nothing else.
    fn take_back(&self, p: &mut Project) {
        let pieces = &mut p.ambient.pieces;
        pieces.retain(|x| !self.touched(&x.id) || self.before.iter().any(|b| b.id == x.id));
        for x in pieces.iter_mut().filter(|x| self.touched(&x.id)) {
            if let Some(b) = self.before.iter().find(|b| b.id == x.id) {
                *x = b.clone();
            }
        }
        // The cast turned the scene on. It goes off again only when nothing else was put up.
        if !self.was_on && p.ambient.pieces == self.before {
            p.ambient.enabled = false;
        }
    }
}

/// The source the piece `id` shows.
fn shown_by(p: &Project, id: &str) -> Option<Source> {
    p.source(&p.ambient.piece(id)?.source).cloned()
}

/// Lets go of what taking back the older casts needs, so a long evening keeps little.
pub(super) fn keep_newest(st: &mut CastSessionStore) {
    let old = st.entries.len().saturating_sub(TAKE_BACK_KEPT);
    for entry in &mut st.entries[..old] {
        entry.change = None;
    }
}

impl Editor {
    fn cast_entry(&self, cast_id: &str) -> Option<TemporaryCastEntry> {
        with_cast(self.session_id, |st| {
            st.entries
                .iter()
                .rev()
                .find(|e| e.cast_id == cast_id)
                .cloned()
        })
    }

    /// Takes the cast `cast_id` off its wall again and puts back what it moved, hid or made
    /// smaller there, as one undo step of its own. An edit made since anywhere else is kept.
    /// `Err` says in plain words why nothing was done.
    pub fn take_back_cast(&mut self, cast_id: &str) -> Result<(), String> {
        let entry = self
            .cast_entry(cast_id)
            .filter(|e| self.project.ambient.piece(&e.piece_id).is_some())
            .ok_or(NOT_UP)?;
        let change = entry.change.ok_or(TOO_OLD)?;
        if !change.stands(&self.project, &entry.piece_id, &entry.surface_id) {
            return Err(CHANGED_SINCE.into());
        }
        self.edit_ambient_named("Take the cast off again", |p| change.take_back(p));
        with_cast_mut(self.session_id, |st| {
            st.entries.retain(|e| e.piece_id != entry.piece_id);
        });
        self.status = "What a phone sent was taken off the wall again.".into();
        self.remote_dirty = true;
        Ok(())
    }

    /// Whether the cast `cast_id` could be taken off again now.
    pub(super) fn cast_stands(&self, cast_id: &str) -> bool {
        self.cast_entry(cast_id).is_some_and(|e| {
            e.change
                .is_some_and(|c| c.stands(&self.project, &e.piece_id, &e.surface_id))
        })
    }

    /// *Keep in room* gave the cast's picture another place on the disk. That is no change to
    /// the wall, so the cast can still be taken off again.
    pub(super) fn note_cast_kept(&mut self, cast_id: &str) {
        let shows = self
            .cast_entry(cast_id)
            .and_then(|e| shown_by(&self.project, &e.piece_id));
        with_cast_mut(self.session_id, |st| {
            let entry = st.entries.iter_mut().rev().find(|e| e.cast_id == cast_id);
            if let Some(change) = entry.and_then(|e| e.change.as_mut()) {
                change.shows = shows;
            }
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::state::ambient::{Content, Put};
    use lumap_control::web::cast::CastRouteAction;
    use lumap_control::web::{RemoteCommand, RemoteRole, RemoteState};
    use lumap_core::cast_rules::{CastKind, ConflictPolicy};
    use lumap_core::project::{demo_project, ClockFace, SourceKind};

    /// A room with two walls and a clock on the first.
    fn room() -> (Editor, String, String) {
        let mut project = demo_project();
        let mut second = project.surfaces[0].clone();
        second.id = "second-wall".into();
        project.surfaces.push(second);
        let first = project.surfaces[0].id.clone();
        let mut e = Editor::new(project, None);
        put_clock(&mut e, "desk-clock", &first);
        (e, first, "second-wall".into())
    }

    fn put_clock(e: &mut Editor, id: &str, surface: &str) {
        e.ambient_put(Put {
            id: id.into(),
            surface: surface.into(),
            content: Content::Kind(SourceKind::Clock {
                face: ClockFace::Digital,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            }),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        })
        .unwrap();
    }

    fn cast(e: &mut Editor, id: &str, wall: &str, policy: ConflictPolicy) {
        let sent = RemoteCommand::Cast(CastRouteAction::CastItem {
            cast_id: Some(id.into()),
            kind: CastKind::TextNote,
            surface_id: wall.into(),
            payload: "Dinner at eight".into(),
            title: None,
            policy_override: Some(policy),
            via_flick: false,
        });
        assert_eq!(e.run_remote_command(sent, 1.0), Ok(true));
    }

    /// *Take it off again* the way a phone's page asks for it.
    fn take_back(e: &mut Editor, id: &str) -> Result<bool, String> {
        let body = serde_json::json!({ "cast_id": id }).to_string();
        let asked = RemoteRole::Room.parse_request_from(
            None,
            "POST",
            "/api/cast/undo",
            &body,
            &RemoteState::default(),
        );
        assert_eq!(asked.status, 200, "{}", asked.body);
        let command = asked.commands.into_iter().next().unwrap();
        e.run_remote_command(command, 2.0)
    }

    #[test]
    fn a_later_edit_elsewhere_stays_and_the_cast_goes() {
        let (mut e, first, second) = room();
        cast(
            &mut e,
            "cast-901",
            &first,
            ConflictPolicy::AutoReplaceExisting,
        );
        assert_eq!(e.cast_surface_occupants(&first).len(), 2);
        // Somebody at the computer works on while the phone still offers to take it off.
        put_clock(&mut e, "hall-clock", &second);
        e.edit_ambient(|p| p.ambient.level = 0.4);

        assert_eq!(take_back(&mut e, "cast-901"), Ok(true));
        assert_eq!(e.cast_surface_occupants(&first).len(), 1, "the note went");
        assert!(e.project.ambient.piece("desk-clock").is_some());
        assert!(e.project.ambient.piece("hall-clock").is_some());
        assert!((e.project.ambient.level - 0.4).abs() < 1e-9);
        // Once only, and lumap's own Undo brings it back.
        assert_eq!(take_back(&mut e, "cast-901"), Err(NOT_UP.into()));
        assert!(e.undo());
        assert_eq!(e.cast_surface_occupants(&first).len(), 2);
    }

    #[test]
    fn a_wall_changed_since_is_left_and_the_phone_is_told() {
        let (mut e, first, _) = room();
        cast(
            &mut e,
            "cast-902",
            &first,
            ConflictPolicy::AutoReplaceExisting,
        );
        e.edit_ambient(|p| p.ambient.pieces[0].opacity = 0.5);
        let after_the_edit = e.project.clone();
        assert_eq!(take_back(&mut e, "cast-902"), Err(CHANGED_SINCE.into()));
        assert_eq!(e.project, after_the_edit, "nothing at all was changed");
    }

    #[test]
    fn it_takes_off_its_own_cast_not_the_newest() {
        let (mut e, first, second) = room();
        cast(
            &mut e,
            "cast-903",
            &first,
            ConflictPolicy::AutoReplaceExisting,
        );
        cast(
            &mut e,
            "cast-904",
            &second,
            ConflictPolicy::AutoReplaceExisting,
        );
        assert_eq!(take_back(&mut e, "cast-903"), Ok(true));
        assert_eq!(e.cast_surface_occupants(&first).len(), 1);
        assert_eq!(
            e.cast_surface_occupants(&second).len(),
            1,
            "the other stays"
        );
        assert_eq!(take_back(&mut e, "cast-none"), Err(NOT_UP.into()));
    }

    #[test]
    fn what_a_cast_moved_hid_or_made_smaller_comes_back() {
        for policy in [
            ConflictPolicy::SideBySideSplit,
            ConflictPolicy::RouteToFreeWall,
            ConflictPolicy::TemporaryOverlay,
        ] {
            let (mut e, first, _) = room();
            e.edit_ambient(|p| p.ambient.enabled = false);
            let before = e.project.ambient.clone();
            cast(&mut e, "cast-905", &first, policy);
            assert!(e.project.ambient.enabled);
            assert_eq!(take_back(&mut e, "cast-905"), Ok(true), "{policy:?}");
            assert_eq!(e.project.ambient, before, "{policy:?}");
            assert_eq!(e.tick_cast_overlays(1.0e9), 0, "nothing is left to expire");
        }
    }

    #[test]
    fn a_new_cast_never_takes_the_place_of_one_kept_from_before() {
        let (mut e, first, second) = room();
        put_clock(&mut e, "cast-text_note-1", &second);
        put_clock(&mut e, "cast-text_note-2", &second);
        let kept = e.project.ambient.pieces.clone();
        cast(
            &mut e,
            "cast-906",
            &first,
            ConflictPolicy::AutoReplaceExisting,
        );
        assert!(kept.iter().all(|k| e.project.ambient.pieces.contains(k)));
        assert_eq!(e.project.ambient.pieces.len(), kept.len() + 1);
    }

    #[test]
    fn only_the_newest_casts_keep_what_undoing_them_needs() {
        let (mut e, first, _) = room();
        for i in 0..=TAKE_BACK_KEPT {
            cast(
                &mut e,
                &format!("many-{i}"),
                &first,
                ConflictPolicy::AutoReplaceExisting,
            );
        }
        assert_eq!(take_back(&mut e, "many-0"), Err(TOO_OLD.into()));
        assert_eq!(
            take_back(&mut e, &format!("many-{TAKE_BACK_KEPT}")),
            Ok(true)
        );
    }
}
