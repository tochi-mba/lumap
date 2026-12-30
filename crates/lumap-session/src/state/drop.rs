//! Drops per-session entries from global side-tables when an [`Editor`] is dropped.

use super::Editor;

impl Drop for Editor {
    fn drop(&mut self) {
        let id = self.session_id;
        super::ambient::ambient_follower::drop_session(id);
        super::ambient::ambient_night::drop_session(id);
        super::ambient::spatial_grab::drop_session(id);
        super::ambient_snapshots::drop_session(id);
        super::arcade_play::game_pause::drop_session(id);
        super::cast::drop_session(id);
        super::companion_mic::drop_session(id);
        super::companion_runtime::drop_session(id);
        super::crowd::drop_session(id);
        super::music::drop_session(id);
        super::notify::drop_session(id);
        super::phone_pointer::drop_session(id);
        super::phones::drop_session(id);
        super::player_seats::drop_session(id);
        super::room_audio::drop_session(id);
        super::session::drop_session(id);
        super::sketchpad::drop_session(id);
        super::spatial_menu::drop_session(id);
    }
}
