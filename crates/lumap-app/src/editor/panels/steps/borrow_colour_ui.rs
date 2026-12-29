//! Borrow a Colour in the library: its tile, and the card that shows the ring, says what it
//! sees and holds the settings. The card is there while the show has a Borrow a Colour.

use super::super::Editor;
use super::content::{apply_to_all, Tile};
use eframe::egui::{self, RichText};
use lumap_core::borrow_colour::{
    read_borrow_colour_state, write_borrow_colour_state, BorrowOrigin, BorrowedColourState,
    RingPlacement, MAX_KEEPS,
};
use lumap_core::geom::Vec2;
use lumap_core::project::Surface;
use lumap_session::borrow_ring::WITHOUT_CAMERA;
use lumap_sources::borrow_colour_src::{self, is_borrow_colour_source};
use std::time::Instant;

/// Shown on the Borrow a Colour card while a show is live.
pub const LOCKED: &str = "Locked while the show is live. The colours on the wall stay as they are.";
const NOTHING_IN_IT: &str = "There is nothing in the ring that can be taken.";
const NOTHING_YET: &str = "Nothing has been borrowed yet.";
/// The colour the picker starts at.
const FIRST_PICK: [u8; 3] = [230, 70, 60];

/// What the tile says under the pointer.
pub(super) fn tile_hint(editor: &Editor) -> String {
    let first = "Hold something with a colour in the ring of light, and the wall takes its colour \
                 (one surface).";
    match &editor.borrow.no_camera {
        Some(why) => format!("{first} {why} {WITHOUT_CAMERA}"),
        None => first.into(),
    }
}

/// The tile's picture: one colour on its way over another, 96 by 54.
pub(super) fn tile_picture(ctx: &egui::Context) -> egui::TextureHandle {
    let memory = egui::Id::unique("borrow-colour-tile");
    if let Some(kept) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(memory)) {
        return kept;
    }
    let frame = borrow_colour_src::tile_picture(96, 54);
    let size = [frame.width as usize, frame.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &frame.rgba);
    let made = ctx.load_texture("borrow-colour-tile", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(memory, made.clone()));
    made
}

/// How much of the projector's picture `surface` spans.
fn span(surface: &Surface) -> f64 {
    let at = |u, v| surface.warp.uv_to_output(Vec2::new(u, v));
    let (a, b, c, d) = (at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0));
    let (e, f) = (c - a, d - b);
    (e.x * f.y - e.y * f.x).abs() / 2.0
}

/// Puts Borrow a Colour on one of `surfaces`, the largest, and its ring on the wall. One: there
/// is one ring to hold a thing in.
pub(super) fn put_on(editor: &mut Editor, surfaces: &[String]) {
    let largest = surfaces
        .iter()
        .filter_map(|id| editor.project.surface(id))
        .max_by(|a, b| span(a).total_cmp(&span(b)))
        .map(|s| s.id.clone());
    let Some(id) = largest else {
        return;
    };
    apply_to_all(editor, &Tile::BorrowColour, std::slice::from_ref(&id));
    if editor
        .project
        .surface(&id)
        .is_some_and(|s| is_borrow_colour_source(&editor.project, &s.source))
    {
        // What keeps the ring down is said on the status line and on the card.
        let _ = editor.show_ring(false, Instant::now());
    }
}

/// The card.
pub(super) fn borrow_colour_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    panel_state: &mut super::super::PanelState,
) {
    let project = &editor.project;
    if !project
        .sources
        .iter()
        .any(|s| is_borrow_colour_source(project, &s.id))
    {
        return;
    }
    let state = read_borrow_colour_state(project);
    crate::theme::card_frame().show(ui, |ui| {
        ui.label(RichText::new("Borrow a Colour settings").small().strong());
        ui.label(editor.borrow.words());
        let main_key = editor.project.camera.main_camera();
        let ir_active =
            !main_key.is_empty() && lumap_sources::camera_hub::health::ir_night_vision(&main_key);
        super::camera_light::night_vision_borrow_colour_notice(ui, ir_active);
        if ir_active && ui.small_button("Choose another camera").clicked() {
            panel_state.workspace = super::super::shell::Workspace::Rig;
        }
        ring_buttons(ui, editor, &state);
        picker(ui, editor);
        kept(ui, &state);
        for note in notes(editor) {
            ui.label(RichText::new(note).small().color(crate::theme::MUTED));
        }
        if editor.show_mode {
            ui.label(RichText::new(LOCKED).small());
        }
        ui.add_enabled_ui(!editor.show_mode, |ui| settings(ui, editor, state))
            .response
            .on_disabled_hover_text(LOCKED);
    });
    ui.add_space(4.0);
}

fn button(ui: &mut egui::Ui, text: &str, hint: &str, why_not: Option<&str>) -> bool {
    ui.add_enabled(why_not.is_none(), egui::Button::new(text))
        .on_hover_text(hint)
        .on_disabled_hover_text(why_not.unwrap_or_default())
        .clicked()
}

fn ring_buttons(ui: &mut egui::Ui, editor: &mut Editor, state: &BorrowedColourState) {
    let refused = editor
        .borrow_refused()
        .or_else(|| {
            let shown = editor.borrow_on_the_wall().is_some();
            (!shown).then_some("Put Borrow a Colour on a surface first.")
        })
        .map(str::to_owned)
        .or_else(|| {
            let missing = editor.borrow.no_camera.as_ref();
            missing.map(|why| format!("{why} {WITHOUT_CAMERA}"))
        });
    ui.horizontal_wrapped(|ui| {
        if editor.borrow.up() {
            if button(
                ui,
                "Take the ring down",
                "The colours stay as they are.",
                None,
            ) {
                editor.stop_ring(Some("The ring is down.".into()));
            }
        } else {
            if button(
                ui,
                "Show the ring",
                "A ring of light on the wall. Hold something in it until the ring is full.",
                refused.as_deref(),
            ) {
                let _ = editor.show_ring(false, Instant::now());
            }
            let nothing = state.primary.is_none().then_some(NOTHING_YET);
            if button(
                ui,
                "Borrow again",
                "The last colour was wrong: what you hold now takes its place.",
                refused.as_deref().or(nothing),
            ) {
                let _ = editor.show_ring(true, Instant::now());
            }
        }
        let takes = editor.borrow.seen().and_then(|s| s.taken_by_hand());
        if button(
            ui,
            "Take it as it is",
            "Takes what is in the ring now, also when it looks grey or like a hand.",
            takes.is_none().then_some(NOTHING_IN_IT),
        ) {
            editor.take_as_it_is();
        }
    });
}

/// A colour without a camera: pick it here, then use it.
fn picker(ui: &mut egui::Ui, editor: &mut Editor) {
    let memory = egui::Id::unique("borrow-colour-pick");
    let mut rgb = ui.data(|d| d.get_temp(memory)).unwrap_or(FIRST_PICK);
    let refused = (!editor.wall_can_be_borrowed()).then_some(lumap_session::borrow_ring::SHOW_ON);
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Pick a colour");
        let picked = ui.color_edit_button_srgb(&mut rgb).labelled_by(label.id);
        if picked.changed() {
            ui.data_mut(|d| d.insert_temp(memory, rgb));
        }
        if button(
            ui,
            "Use this colour",
            "The wall takes this colour as if you had held it in the ring.",
            refused,
        ) {
            let rgb = rgb.map(|v| f32::from(v) / 255.0);
            editor.borrow_colour(rgb, BorrowOrigin::ManualPick, false);
        }
    });
}

/// The colours the wall has, the newest first.
fn kept(ui: &mut egui::Ui, state: &BorrowedColourState) {
    let kept = state.kept();
    if kept.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Borrowed so far");
        for swatch in kept {
            let (at, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
            let [r, g, b] = swatch
                .rgb
                .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            ui.painter()
                .rect_filled(at, 3.0, egui::Color32::from_rgb(r, g, b));
            ui.label(&swatch.name);
        }
    });
}

fn notes(editor: &Editor) -> Vec<String> {
    let mut notes = Vec::new();
    if let Some(why) = &editor.borrow.no_camera {
        notes.push(format!("{why} {WITHOUT_CAMERA}"));
    }
    if editor.borrow_on_the_wall().is_none() {
        notes.push("It is on no surface now. Press its tile to put it on one.".into());
    } else if !editor.borrow_knows_edges() {
        notes.push(
            "This wall was not scanned, so a colour spreads evenly. Scan it, and the colour runs \
             along the real edges."
                .into(),
        );
    }
    notes
}

/// What the ring's place is called in the list.
fn place_name(ring: &RingPlacement) -> String {
    match ring {
        RingPlacement::Left => "Left".into(),
        RingPlacement::Right => "Right".into(),
        RingPlacement::Surface(id) => format!("Surface: {id}"),
    }
}

fn settings(ui: &mut egui::Ui, editor: &mut Editor, mut state: BorrowedColourState) {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Where the ring waits");
        let surfaces = editor.project.surfaces.iter();
        let places: Vec<RingPlacement> = [RingPlacement::Right, RingPlacement::Left]
            .into_iter()
            .chain(surfaces.map(|s| RingPlacement::Surface(s.id.clone())))
            .collect();
        egui::ComboBox::from_id_salt("lumap-borrow-ring-place")
            .selected_text(place_name(&state.ring))
            .show_ui(ui, |ui| {
                for place in places {
                    let name = place_name(&place);
                    changed |= ui.selectable_value(&mut state.ring, place, name).clicked();
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text(
                "The side of the wall the ring is on. With a scan it moves a little, to bare wall.",
            );
    });
    let mut done = false;
    let mut slider = |ui: &mut egui::Ui, name: &str, hint: &str, slider: egui::Slider<'_>| {
        ui.horizontal(|ui| {
            let label = ui.label(name);
            let r = ui.add(slider).labelled_by(label.id).on_hover_text(hint);
            done |= r.drag_stopped() || r.lost_focus();
            r.changed()
        })
        .inner
    };
    let mut boost = state.boost_pct;
    if slider(
        ui,
        "Boost (%)",
        "How much stronger than on the thing itself the colour is on the wall.",
        egui::Slider::new(&mut boost, 0.0..=100.0).fixed_decimals(0),
    ) {
        state.set_boost(boost);
        changed = true;
    }
    let mut keeps = state.keeps;
    if slider(
        ui,
        "Keeps",
        "How many borrowed colours the wall drifts through, one at a time.",
        egui::Slider::new(&mut keeps, 1..=MAX_KEEPS),
    ) {
        state.set_keeps(keeps);
        changed = true;
    }
    let mut seam = state.seam;
    if state.secondary.is_some()
        && slider(
            ui,
            "Colour seam",
            "Where the two newest colours meet.",
            egui::Slider::new(&mut seam, 0.0..=1.0).fixed_decimals(2),
        )
    {
        state.set_seam(seam);
        changed = true;
    }
    if changed {
        editor.edit_named("Borrow a Colour settings", move |p| {
            write_borrow_colour_state(p, &state);
        });
        editor.sync_live_sources();
    }
    if done {
        editor.commit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_mode_locked_copy_agrees_with_borrow_ring_show_on() {
        assert!(!LOCKED.contains("still work"));
        assert!(LOCKED.contains("stay as they are"));
        assert!(lumap_session::borrow_ring::SHOW_ON.contains("stay as they are"));
    }
}
