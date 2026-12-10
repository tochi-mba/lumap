//! What the lab may do while the show is live: what a person at the show-mode screen can do
//! (the keys, OSC, the phone remote), and nothing that edits the show. Every action is named
//! here, with no catch-all, so a new action cannot be added without deciding.

use lumap_control::lab::Action;

/// Why `action` is refused while the show is live, or `None` when it may run then. `wall_free`
/// is true when no show is running, only the ambient scene, which steps aside for a pattern
/// and comes back: a room that idles in ambient is always live and must still be checkable.
pub fn refused_live(action: &Action, wall_free: bool) -> Option<&'static str> {
    match action {
        // Looking around, and pacing, change nothing on the wall.
        Action::Step { .. } | Action::Select { .. } | Action::Wait { .. } => None,
        // Transport and live control, as the keys, OSC and the phone remote do it.
        Action::Go { .. }
        | Action::StopShow
        | Action::Param { .. }
        | Action::Seek { .. }
        | Action::Recording { .. } => None,
        // Saving (Ctrl+S works live), going live again and leaving.
        Action::Save { .. } | Action::GoLive | Action::LeaveLive => None,
        // A projector's window that closed can be opened again; it cannot be closed live.
        Action::OpenWindow { .. } => None,
        Action::CloseWindow { .. } => Some("A projector's window stays open during the show."),
        // Keeping the camera open, or holding it off, edits nothing; choosing another does.
        Action::Camera { device, .. } => device
            .is_some()
            .then_some("Leave show mode to choose another camera."),
        // The scans follow the camera so live camera content keeps lining up.
        Action::FollowCamera { .. } => None,
        Action::Open { .. } | Action::Demo | Action::New { .. } => {
            Some("Leave show mode to open or start another show.")
        }
        Action::AddSurface { .. }
        | Action::StraightScreen { .. }
        | Action::OutlineSurface { .. }
        | Action::BalanceLevels
        | Action::SquareSurface { .. }
        | Action::AcrossRoom { .. }
        | Action::SharePicture { .. }
        | Action::OwnPicture { .. }
        | Action::Pin { .. }
        | Action::Unpin { .. }
        | Action::SetCorners { .. }
        | Action::ApplyLook { .. } => Some("Leave show mode to change the surfaces."),
        Action::StoreCue { .. } => Some("Leave show mode to store a cue."),
        Action::AddSongs { .. } | Action::MakeShow { .. } | Action::ClearShow => {
            Some("Leave show mode to change the music or the made show.")
        }
        Action::Identify | Action::Overlay { .. } | Action::ShowPattern { .. } if wall_free => None,
        Action::Identify => Some(
            "A show is running: wait for it to end, or leave show mode, to identify the projectors.",
        ),
        Action::Overlay { .. } | Action::ShowPattern { .. } => Some(
            "A show is running: wait for it to end, or leave show mode, to put up a pattern.",
        ),
        Action::Undo | Action::Redo => Some("Leave show mode to undo or redo."),
        // The ambient scene, Game Mode, and the controller lamp work while live too.
        Action::Ambient { .. }
        | Action::AmbientPut { .. }
        | Action::AmbientRemove { .. }
        | Action::AmbientClear
        | Action::AmbientKeepWall
        | Action::Game { .. }
        | Action::Lamp { .. }
        | Action::Notify { .. }
        | Action::Rule { .. } => None,
        Action::AddSource { .. } => {
            Some("Leave show mode to add content to the show (ambient_put works while live).")
        }
        Action::SetContent { .. } => Some("Leave show mode to change the surfaces."),
    }
}
