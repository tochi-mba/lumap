//! The canvas while the built-in game plays: pressing or dragging on the projector picture
//! steers the paddle to the pointer and a click launches a waiting ball; while the game is
//! paused the canvas says so instead of quietly taking the clicks.

use super::handles::Mapping;
use super::panels::steps::arcade_banner::DARK_NOTE;
use super::Editor;
use eframe::egui::{self, Color32, Rect};
use lumap_session::state::game_pause::PhonesAway;
use lumap_session::state::game_players::AwayPlayers;

/// What the canvas says over a paused game.
pub const PAUSED_NOTE: &str =
    "The game is paused. Resume game in the bar above, or Exit to wall to edit surfaces.";

/// Runs the canvas's part of the game for one frame.
pub fn play(
    ui: &egui::Ui,
    editor: &mut Editor,
    response: &egui::Response,
    rect: Rect,
    output_id: &str,
) {
    if editor.builtin_game_paused() {
        let waits = editor.waiting_for_players().map(AwayPlayers::words);
        let waits = waits.or_else(|| editor.waiting_for_phones().map(PhonesAway::words));
        paused_note(ui, rect, waits.as_deref().unwrap_or(PAUSED_NOTE));
        return;
    }
    if editor.game_waits_for_light() {
        paused_note(ui, rect, DARK_NOTE);
        return;
    }
    let pressed = response.is_pointer_button_down_on() || response.dragged();
    if !(pressed || response.clicked()) {
        return;
    }
    let Some(pos) = response.interact_pointer_pos() else {
        return;
    };
    let at = Mapping { rect }.to_norm(pos);
    let launch = response.clicked()
        && editor
            .builtin_game_hud()
            .is_some_and(|h| h.waiting_launch || h.game.press_plays());
    let steered = editor.steer_builtin_game_from_canvas(
        output_id,
        [at.x, at.y],
        launch,
        std::time::Instant::now(),
    );
    if launch && !steered {
        // Off the game's one surface: a click still launches the ball.
        editor.launch_builtin_game();
    }
    if pressed {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
}

fn paused_note(ui: &egui::Ui, rect: Rect, words: &str) {
    let painter = ui.painter_at(rect);
    let font = egui::FontId::proportional(14.0);
    let galley = painter.layout(
        words.to_string(),
        font,
        crate::theme::TEXT,
        (rect.width() - 48.0).max(120.0),
    );
    let at = rect.center() - galley.size() * 0.5;
    let back = Rect::from_min_size(at, galley.size()).expand2(egui::vec2(12.0, 8.0));
    painter.rect_filled(back, 6.0, crate::theme::RAISED.gamma_multiply(0.95));
    painter.rect_stroke(
        back,
        6.0,
        egui::Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    painter.galley(at, galley, Color32::WHITE);
}
