//! **Character** fold on the pet card: name, four sliders that change what the pet chooses to
//! do, a plain-English summary line, and kind interaction buttons that work with or without a
//! camera.

use super::super::super::Editor;
use super::super::param_menu::{moved, param_menu, plain};
use eframe::egui::{self, RichText};
use lumap_core::pet::{PetCharacter, PetConfig, PetInteraction, PetLook, NAME_MAX};

/// Accessible name for the energy slider.
pub const LAZY_TO_LIVELY: &str = "Lazy to lively";
/// Accessible name for the boldness slider.
pub const SHY_TO_BOLD: &str = "Shy to bold";
/// Accessible name for the cheekiness slider.
pub const SWEET_TO_CHEEKY: &str = "Sweet to cheeky";
/// Accessible name for the voice slider.
pub const QUIET_TO_NOISY: &str = "Quiet to noisy";
/// Shown when the pet is not yet on any mapped surface.
pub const PUT_ON_SURFACE: &str = "Put the pet on a surface first";
/// Shown when a camera is configured.
pub const CAMERA_NOTE: &str =
    "It can also see hands and people. The pictures stay on this computer.";

/// What the Character fold changed this frame.
#[derive(Default)]
pub struct CharacterChanges {
    /// True when any slider or name changed.
    pub changed: bool,
    /// True when the name edit finished.
    pub named: bool,
    /// Slider responses to finalize undo drags on.
    pub dragged: Vec<egui::Response>,
}

fn slider_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    addr: &str,
    name: &str,
    low: &str,
    high: &str,
    value: &mut f64,
) -> egui::Response {
    let r = ui
        .horizontal(|ui| {
            let sr = ui.label(name);
            ui.label(RichText::new(low).weak().small());
            let resp = ui
                .add(egui::Slider::new(value, 0.0..=1.0).show_value(false))
                .labelled_by(sr.id);
            ui.label(RichText::new(high).weak().small());
            resp
        })
        .inner;
    param_menu(&r, editor, addr, Some((0.0, 1.0)), plain);
    r
}

/// Renders the **Character** fold inside a pet's card.
pub fn controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    cfg: &mut PetConfig,
) -> CharacterChanges {
    let mut out = CharacterChanges::default();
    let on_surface = editor.project.surfaces.iter().any(|s| s.source == id);
    let has_camera = !editor.project.camera.main_camera().is_empty();

    egui::CollapsingHeader::new("Character")
        .id_salt(("pet-character", id))
        .default_open(true)
        .show(ui, |ui| {
            let mut pet_name = cfg
                .look
                .as_ref()
                .map(|l| l.name.clone())
                .unwrap_or_default();
            let nr = ui
                .horizontal(|ui| {
                    let lbl = ui.label("Name");
                    ui.add(
                        egui::TextEdit::singleline(&mut pet_name)
                            .char_limit(NAME_MAX)
                            .desired_width(140.0),
                    )
                    .labelled_by(lbl.id)
                })
                .inner;
            if nr.changed() {
                cfg.look.get_or_insert_with(PetLook::default).name = pet_name;
                out.changed = true;
            }
            if nr.lost_focus() {
                out.named = true;
            }

            let mut ch = cfg.character.unwrap_or_default();
            let mut touched = false;
            for (key, title, low, high, val) in [
                ("energy", LAZY_TO_LIVELY, "Lazy", "Lively", &mut ch.energy),
                ("boldness", SHY_TO_BOLD, "Shy", "Bold", &mut ch.boldness),
                (
                    "cheekiness",
                    SWEET_TO_CHEEKY,
                    "Sweet",
                    "Cheeky",
                    &mut ch.cheekiness,
                ),
                ("voice", QUIET_TO_NOISY, "Quiet", "Noisy", &mut ch.voice),
            ] {
                let r = slider_row(
                    ui,
                    editor,
                    &format!("/source/{id}/character/{key}"),
                    title,
                    low,
                    high,
                    val,
                );
                if moved(&r) {
                    touched = true;
                    out.changed = true;
                }
                out.dragged.push(r);
            }
            if touched {
                cfg.character = Some(PetCharacter::clamped(ch));
            }
            ui.label(RichText::new(ch.summary()).weak().small());

            ui.horizontal_wrapped(|ui| {
                for action in PetInteraction::ALL {
                    let btn = ui
                        .add_enabled(on_surface, egui::Button::new(action.label()))
                        .on_disabled_hover_text(PUT_ON_SURFACE);
                    if btn.clicked() {
                        editor.status = action.reaction(cfg.called());
                    }
                }
            });
            if !on_surface {
                ui.label(RichText::new(PUT_ON_SURFACE).weak().small());
            }
            if has_camera {
                ui.label(RichText::new(CAMERA_NOTE).weak().small());
            }
        });

    out
}
