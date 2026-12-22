//! *From here...*: where the picked piece's sound comes from, on a small picture of the room from
//! above. The wall is the line, the seat is in front of it, and what is above the line is farther
//! away. The sound is a dot, moved by dragging, with the arrow keys or as two numbers. It sets
//! the place a sound already has (`at` and `depth`), so nothing here can be beside or behind you.

use crate::editor::panels::param_menu::moved;
use crate::editor::Editor;
use crate::theme::{INK, LINE, MUTED, SIGNAL, TEXT};
use eframe::egui::{self, Key, Pos2, Rect, Response, RichText, Sense, Stroke};
use lumap_core::geom::Vec2;
use lumap_core::project::ambient_sound::PieceSound;
use lumap_core::project::{Piece, Surface};

/// The button that opens the picture.
const FROM_HERE: &str = "From here...";
/// The two numbers, and the button that lets the sound follow its piece again.
const ACROSS: &str = "Sound across";
const FAR: &str = "Sound far away";
const BACK: &str = "Back to the piece";
/// A dot dragged this near to the middle of its piece belongs to the piece again.
const SNAP: f64 = 0.03;

/// The accessible name of the picture of the piece called `id`.
fn picture_name(id: &str) -> String {
    format!("Place of the sound of {id}")
}

/// The middle of `piece` on its projector's picture (0 to 1).
fn middle(piece: &Piece, surface: &Surface) -> Vec2 {
    piece
        .zone
        .map_or_else(|| surface.warp.centre(), |z| z.warp(&surface.warp).centre())
}

/// `v` from 0 to 1, or `or` when it is not a number.
fn unit(v: f64, or: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        or
    }
}

/// Where `sound` is heard from: across the projector's picture (x) and how far away (y).
fn spot(sound: &PieceSound, own: Vec2) -> Vec2 {
    Vec2::new(
        unit(sound.at.map_or(own.x, |a| a[0]), 0.5),
        unit(sound.depth, 0.0),
    )
}

/// `sound` moved to `x` across the wall, at the height it had.
fn moved_across(sound: &PieceSound, own: Vec2, x: f64) -> PieceSound {
    PieceSound {
        at: Some([x.clamp(0.0, 1.0), sound.at.map_or(own.y, |a| a[1])]),
        ..sound.clone()
    }
}

/// `sound` moved to `far` away.
fn moved_away(sound: &PieceSound, far: f64) -> PieceSound {
    PieceSound {
        depth: far.clamp(0.0, 1.0),
        ..sound.clone()
    }
}

/// The part of the picture `rect` a dot can be in; its lower edge is the wall.
fn field(rect: Rect) -> Rect {
    Rect::from_min_max(
        rect.min + egui::vec2(12.0, 10.0),
        rect.max - egui::vec2(12.0, 34.0),
    )
}

/// Where a spot is drawn.
fn to_screen(field: Rect, at: Vec2) -> Pos2 {
    Pos2::new(
        field.min.x + at.x as f32 * field.width(),
        field.max.y - at.y as f32 * field.height(),
    )
}

/// The spot under a point of the screen.
fn to_spot(field: Rect, p: Pos2) -> Vec2 {
    Vec2::new(
        f64::from((p.x - field.min.x) / field.width()).clamp(0.0, 1.0),
        f64::from((field.max.y - p.y) / field.height()).clamp(0.0, 1.0),
    )
}

/// A spot in words.
fn reads(at: Vec2) -> String {
    format!("{:.0}% across, {:.0}% far away", at.x * 100.0, at.y * 100.0)
}

/// The button, and the picture while it is open; nothing for a silent piece.
pub(super) fn show(ui: &mut egui::Ui, editor: &mut Editor, piece: &Piece) {
    let Some(sound) = &piece.sound else {
        return;
    };
    let Some(surface) = editor.project.surface(&piece.surface) else {
        return;
    };
    let own = middle(piece, surface);
    let output = surface.output.clone();
    let key = egui::Id::unique("lumap-sound-place-open");
    let mut open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or_default();
    if ui
        .selectable_label(open, FROM_HERE)
        .on_hover_text("Choose where along the wall this sound comes from, and how far away it is.")
        .clicked()
    {
        open = !open;
        ui.data_mut(|d| d.insert_temp(key, open));
    }
    if !open {
        return;
    }
    if sound.track.is_some() {
        note(
            ui,
            "This sound follows its track, so it moves by itself. Take the track off under \
             Customize to place it by hand.",
        );
        return;
    }
    let (dragged, mut done) = picture(ui, editor, piece, sound, own, &output);
    let (typed, typed_done) = numbers(ui, sound, own);
    done |= typed_done;
    note(
        ui,
        "Sideways is along the wall, up is farther away. With the scene on the wall and its \
         sounds on, you hear it move.",
    );
    if let Some(next) = dragged.or(typed) {
        editor.edit_ambient_live(false, |p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == piece.id) {
                piece.sound = Some(next);
            }
        });
    }
    if done {
        editor.commit();
        editor.keep_room_ambient();
    }
}

fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).weak().small());
}

/// The picture: the sound moved on it, if it was, and whether that move is over.
fn picture(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    piece: &Piece,
    sound: &PieceSound,
    own: Vec2,
    output: &str,
) -> (Option<PieceSound>, bool) {
    let width = ui.available_width().clamp(80.0, 320.0);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(width, 130.0), Sense::click_and_drag());
    let name = picture_name(&piece.id);
    r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Image, true, name.clone()));
    let at = spot(sound, own);
    r.ctx
        .accesskit_node_builder(r.id, |node| node.set_value(reads(at)));
    let field = field(rect);
    paint_room(ui, rect, field, own);
    others(ui, editor, piece, output, rect, &r);
    let ring = if r.has_focus() || r.hovered() {
        TEXT
    } else {
        INK
    };
    ui.painter_at(rect)
        .circle(to_screen(field, at), 6.0, SIGNAL, Stroke::new(2.0, ring));

    if r.clicked() || r.drag_started() {
        r.request_focus();
    }
    let mut next = None;
    if r.dragged() || r.clicked() {
        next = r.interact_pointer_pos().map(|pos| {
            let to = to_spot(field, pos);
            let mut placed = moved_away(&moved_across(sound, own, to.x), to.y);
            if (to.x - own.x).abs() < SNAP {
                placed.at = None;
            }
            placed
        });
    }
    let mut keyed = false;
    if r.has_focus() {
        let (x, y) = arrows(ui, r.id);
        if x != 0.0 {
            next = Some(moved_across(sound, own, at.x + x));
            keyed = true;
        }
        if y != 0.0 {
            next = Some(moved_away(next.as_ref().unwrap_or(sound), at.y + y));
            keyed = true;
        }
    }
    // Each move is an undo step of its own.
    if r.drag_started() || r.clicked() || keyed {
        editor.commit();
    }
    (next, r.drag_stopped() || r.clicked() || keyed)
}

/// How far the arrow keys move the dot now: a hundredth each, a tenth with Shift; up is farther.
fn arrows(ui: &egui::Ui, id: egui::Id) -> (f64, f64) {
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            id,
            egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        );
    });
    ui.input(|i| {
        let step = if i.modifiers.shift { 0.1 } else { 0.01 };
        let mut by = (0.0, 0.0);
        for (key, x, y) in [
            (Key::ArrowLeft, -step, 0.0),
            (Key::ArrowRight, step, 0.0),
            (Key::ArrowUp, 0.0, step),
            (Key::ArrowDown, 0.0, -step),
        ] {
            if i.key_pressed(key) {
                by.0 += x;
                by.1 += y;
            }
        }
        by
    })
}

/// The place as two numbers, and the way back to the piece: the sound changed by them, if it
/// was, and whether that change is over.
fn numbers(ui: &mut egui::Ui, sound: &PieceSound, own: Vec2) -> (Option<PieceSound>, bool) {
    let at = spot(sound, own);
    let (mut next, mut done) = (None, false);
    ui.horizontal_wrapped(|ui| {
        let (x, x_done) = percent(
            ui,
            ACROSS,
            "0% is the left edge of this projector's picture, 100% the right edge.",
            at.x,
        );
        let (far, far_done) = percent(
            ui,
            FAR,
            "0% is close and bright, 100% quiet and muffled, as from down a hallway.",
            at.y,
        );
        next = x
            .map(|x| moved_across(sound, own, x))
            .or_else(|| far.map(|far| moved_away(sound, far)));
        done = x_done || far_done;
        if ui
            .add_enabled(sound.at.is_some(), egui::Button::new(BACK).small())
            .on_hover_text("Let the sound come from the middle of its piece again.")
            .on_disabled_hover_text("The sound comes from its piece already.")
            .clicked()
        {
            next = Some(PieceSound {
                at: None,
                ..sound.clone()
            });
            done = true;
        }
    });
    (next, done)
}

/// One number from 0 to 1, shown as a percentage: its new value, and whether it is settled.
fn percent(ui: &mut egui::Ui, label: &str, hint: &str, v: f64) -> (Option<f64>, bool) {
    let label = ui.label(label);
    let mut pct = (v * 100.0).round();
    let r = ui
        .add(
            egui::DragValue::new(&mut pct)
                .range(0.0..=100.0)
                .speed(0.5)
                .suffix("%")
                .fixed_decimals(0)
                .update_while_editing(false),
        )
        .labelled_by(label.id)
        .on_hover_text(hint);
    (
        moved(&r).then_some(pct / 100.0),
        r.drag_stopped() || (r.changed() && !r.dragged()),
    )
}

/// The wall, the seat in front of it, and a mark where the piece itself is.
fn paint_room(ui: &egui::Ui, rect: Rect, field: Rect, own: Vec2) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, INK);
    painter.rect_stroke(rect, 4.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    painter.line_segment(
        [field.left_bottom(), field.right_bottom()],
        Stroke::new(3.0, MUTED),
    );
    let mark = to_screen(field, Vec2::new(unit(own.x, 0.5), 0.0));
    painter.line_segment(
        [mark - egui::vec2(0.0, 8.0), mark + egui::vec2(0.0, 8.0)],
        Stroke::new(1.0, SIGNAL),
    );
    let small = egui::FontId::proportional(10.0);
    painter.text(
        field.left_bottom() + egui::vec2(0.0, 6.0),
        egui::Align2::LEFT_TOP,
        "Wall",
        small.clone(),
        MUTED,
    );
    painter.text(
        Pos2::new(field.center().x, rect.max.y - 4.0),
        egui::Align2::CENTER_BOTTOM,
        "Seat",
        small,
        MUTED,
    );
}

/// The other sounds on the same projector, dimmed. They are only shown: they take no click.
fn others(
    ui: &egui::Ui,
    editor: &Editor,
    piece: &Piece,
    output: &str,
    rect: Rect,
    picture: &Response,
) {
    let painter = ui.painter_at(rect);
    for other in &editor.project.ambient.pieces {
        let (Some(sound), Some(surface)) = (&other.sound, editor.project.surface(&other.surface))
        else {
            continue;
        };
        if other.id == piece.id || surface.output != output || sound.track.is_some() {
            continue;
        }
        let at = spot(sound, middle(other, surface));
        let dot = to_screen(field(rect), at);
        painter.circle_filled(dot, 4.0, MUTED);
        painter.text(
            dot + egui::vec2(6.0, 0.0),
            egui::Align2::LEFT_CENTER,
            &other.id,
            egui::FontId::proportional(9.0),
            MUTED,
        );
        let r = ui.interact(
            Rect::from_center_size(dot, egui::vec2(8.0, 8.0)),
            picture.id.with(&other.id),
            Sense::hover(),
        );
        let name = format!("Sound of {}: {}", other.id, reads(at));
        r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Image, true, name.clone()));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::ui_tests::{click, drag, harness, settings_guard, settle, workspace};
    use crate::editor::LumapApp;
    use eframe::egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    use egui_kittest::Harness;
    use lumap_core::project::{demo_project, Project};
    use lumap_sources::soundscape::Soundscape;

    /// The Ambient workspace with "rain" and "lamp" sounding on the left wall and lamp, the one
    /// on top, picked on the room canvas.
    fn on_lamp(track: Option<&str>) -> Harness<'static, LumapApp> {
        let mut project = demo_project();
        project.ambient.pieces.clear();
        let mut rain = Piece::new("rain", "wall-left", "grid");
        rain.sound = Some(PieceSound {
            at: Some([0.2, 0.5]),
            depth: 0.3,
            ..PieceSound::new(Soundscape::Rain.path())
        });
        let mut lamp = Piece::new("lamp", "wall-left", "grid");
        lamp.sound = Some(PieceSound {
            track: track.map(Into::into),
            ..PieceSound::new(Soundscape::Hearth.path())
        });
        project.ambient.pieces.extend([rain, lamp]);
        let mut h = harness(Editor::new(project, None));
        workspace(&mut h, "Ambient");
        click(&mut h, "Room canvas");
        assert_eq!(h.state().editor.ambient_selected.as_deref(), Some("lamp"));
        click(&mut h, FROM_HERE);
        h
    }

    fn sound(project: &Project) -> PieceSound {
        project
            .ambient
            .piece("lamp")
            .unwrap()
            .sound
            .clone()
            .unwrap()
    }

    fn undo_len(h: &Harness<'static, LumapApp>) -> usize {
        h.state().editor.history.undo_len()
    }

    /// The part of the picture dots can be in, once it is scrolled into view.
    fn on_picture(h: &mut Harness<'static, LumapApp>) -> Rect {
        let name = picture_name("lamp");
        h.get_by_label(&name).scroll_to_me();
        h.run_steps(20);
        // Again where it has come to rest, as `click` does.
        h.get_by_label(&name).scroll_to_me();
        h.run_steps(6);
        field(h.get_by_label(&name).rect())
    }

    #[test]
    fn a_sound_is_dragged_along_the_wall_and_away_as_one_undo_step_and_saved() {
        let _settings = settings_guard();
        let mut h = on_lamp(None);
        let field = on_picture(&mut h);
        let steps = undo_len(&h);
        let from = to_screen(field, Vec2::new(0.5, 0.0));
        drag(&mut h, from, to_screen(field, Vec2::new(0.25, 0.6)));

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("placed.lumap.toml");
        h.state_mut().editor.save_as(&file).unwrap();
        let kept = sound(&Project::load(&file).unwrap());
        assert!((kept.at.unwrap()[0] - 0.25).abs() < 0.02, "{kept:?}");
        assert!((kept.depth - 0.6).abs() < 0.02, "{kept:?}");

        assert_eq!(undo_len(&h), steps + 1, "one drag is one step");
        assert!(h.state_mut().editor.undo());
        let back = sound(&h.state().editor.project);
        assert_eq!(back, PieceSound::new(Soundscape::Hearth.path()));
    }

    #[test]
    fn a_sound_dropped_on_its_piece_belongs_to_the_piece_again() {
        let _settings = settings_guard();
        let mut h = on_lamp(None);
        let field = on_picture(&mut h);
        let away = to_screen(field, Vec2::new(0.8, 0.5));
        drag(&mut h, to_screen(field, Vec2::new(0.5, 0.0)), away);
        assert!(sound(&h.state().editor.project).at.is_some());
        let field = on_picture(&mut h);
        let away = to_screen(field, Vec2::new(0.8, 0.5));
        // The middle of the left wall is 50.5% across: this is near it, not on it.
        drag(&mut h, away, to_screen(field, Vec2::new(0.52, 0.5)));
        let snapped = sound(&h.state().editor.project);
        assert_eq!(snapped.at, None);
        assert!((snapped.depth - 0.5).abs() < 0.02, "{snapped:?}");
        // The dot that was dragged has the keyboard.
        h.key_press(Key::ArrowUp);
        settle(&mut h);
        let farther = sound(&h.state().editor.project).depth;
        assert!((farther - snapped.depth - 0.01).abs() < 1e-6, "{farther}");
    }

    #[test]
    fn the_arrow_keys_move_the_sound_and_the_button_puts_it_back() {
        let _settings = settings_guard();
        let mut h = on_lamp(None);
        on_picture(&mut h);
        let steps = undo_len(&h);
        h.get_by_label(&picture_name("lamp")).focus();
        settle(&mut h);
        h.key_press(Key::ArrowRight);
        settle(&mut h);
        h.key_press(Key::ArrowUp);
        settle(&mut h);
        let now = sound(&h.state().editor.project);
        assert!((now.at.unwrap()[0] - 0.515).abs() < 1e-6, "{now:?}");
        assert!((now.depth - 0.01).abs() < 1e-6, "{now:?}");
        assert_eq!(undo_len(&h), steps + 2, "one press is one step");

        click(&mut h, BACK);
        assert_eq!(sound(&h.state().editor.project).at, None);
        assert!(h.get_by_label(BACK).accesskit_node().is_disabled());
    }

    #[test]
    fn each_sound_and_both_numbers_have_names() {
        let _settings = settings_guard();
        let h = on_lamp(None);
        assert!(h.query_by_label(&picture_name("lamp")).is_some());
        assert!(h
            .query_by_label("Sound of rain: 20% across, 30% far away")
            .is_some());
        for number in [ACROSS, FAR] {
            assert!(
                h.query_by_role_and_label(Role::SpinButton, number)
                    .is_some(),
                "{number}"
            );
        }
    }

    #[test]
    fn a_sound_on_a_track_says_so_and_has_no_picture() {
        let _settings = settings_guard();
        let h = on_lamp(Some("walk.json"));
        assert!(h
            .query_by_label_contains("This sound follows its track")
            .is_some());
        assert!(h.query_by_label(&picture_name("lamp")).is_none());
    }
}
