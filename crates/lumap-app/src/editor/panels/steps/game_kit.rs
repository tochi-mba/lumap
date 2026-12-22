//! The Complete Game Kit dialog: which engine packs to write beside `stage.json`, the role a
//! game gives each surface, and the folder it all goes to.

#[path = "film_kit.rs"]
pub mod film_kit;

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use crate::editor::web_page_ui::refuse_all_but_a_person;
use eframe::egui::{self, RichText};
use lumap_core::game::{infer_surface_role, SURFACE_ROLES};
use lumap_session::scan::room3d::Room3d;
use lumap_session::stage_kit::room_pictures::{no_depth, no_photo, RoomScan};
use lumap_session::stage_kit::KitPacks;
use std::time::Duration;

/// Opens the dialog.
pub const GAME_KIT: &str = "Export Complete Game Kit...";
/// The dialog's heading.
pub const KIT_TITLE: &str = "Complete Game Kit";
/// Each projector's baked warp and blend maps.
pub const KIT_BAKED: &str = "Baked warps for every projector";
/// Unity's Built-in pipeline pack.
pub const KIT_BUILTIN: &str = "Unity Built-in pipeline";
/// Unity's URP pack.
pub const KIT_URP: &str = "Unity URP";
/// Unity's HDRP pack.
pub const KIT_HDRP: &str = "Unity HDRP";
/// The Godot 4 pack.
pub const KIT_GODOT: &str = "Godot 4";
/// The `TouchDesigner` script.
pub const KIT_TOUCHDESIGNER: &str = "TouchDesigner";
/// The depth picture, from the last scan.
pub const KIT_DEPTH: &str = "A depth picture of the room";
/// The scan's photo of the room.
pub const KIT_PHOTO: &str = "The photo of the room";
/// Asked at every export with [`KIT_PHOTO`] ticked: it shows somebody's home.
pub const KIT_PHOTO_ASK: &str = "Put the photo of your room in the kit?";
/// Yes to [`KIT_PHOTO_ASK`].
pub const KIT_PHOTO_YES: &str = "Put it in";
/// No to [`KIT_PHOTO_ASK`]: what the keyboard is on.
pub const KIT_PHOTO_NO: &str = "Leave it out";
/// What the photo means for the person whose room it is.
const PHOTO_HINT: &str = "This is a picture of your room. Anyone you give the kit to can see it.";
/// Asks for the folder and writes the kit.
pub const KIT_EXPORT: &str = "Choose a folder and export the kit";
/// Closes the dialog.
pub const KIT_CLOSE: &str = "Close the kit dialog";

/// Whether the dialog asks [`KIT_PHOTO_ASK`] now, kept with the context while it is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Asking {
    #[default]
    No,
    /// From the next frame on, when the question first shows.
    Begins,
    Shown,
}

fn asking_id() -> egui::Id {
    egui::Id::unique("lumap-game-kit-photo-ask")
}

/// The accessible name of a surface's role menu.
#[must_use]
pub fn role_label(surface: &str) -> String {
    format!("Role of {surface}")
}

/// What the role menu says for "the role the name suggests".
fn auto_text(surface: &str) -> String {
    format!("Auto ({})", infer_surface_role(surface))
}

/// The button that opens the dialog, ticking every pack, plus the Film & Story Kit buttons.
pub fn open_button(ui: &mut egui::Ui, state: &mut PanelState) {
    if ui
        .button(GAME_KIT)
        .on_hover_text(
            "Writes stage.json (every surface's corners, masks and role, the room's features \
             and readable places), the template picture, each projector's baked warp, and \
             starter scripts for Unity (Built-in, URP, HDRP), Godot 4 and TouchDesigner",
        )
        .clicked()
    {
        state.game_kit = Some(KitPacks::ALL);
        ui.data_mut(|d| d.remove::<Asking>(asking_id()));
    }
    film_kit::open_buttons(ui);
}

/// The dialog, while it is open.
pub fn dialog(
    ctx: &egui::Context,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    film_kit::dialogs(ctx, editor);
    let Some(mut packs) = state.game_kit else {
        return;
    };
    let scans = editor.kit_room_scans();
    let mut asking = ctx
        .data(|d| d.get_temp::<Asking>(asking_id()))
        .unwrap_or_default();
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("lumap-game-kit"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_width(440.0);
            ui.heading(KIT_TITLE);
            ui.label(
                RichText::new(
                    "Everything Unity, Godot or TouchDesigner needs to draw on this room: the \
                 layout as stage.json (version 2), and what to start from.",
                )
                .weak()
                .small(),
            );
            ui.add_space(6.0);
            ui.checkbox(&mut packs.baked_warp, KIT_BAKED).on_hover_text(
                "baked_warp.json with warp and blend maps, to play mapped without lumap",
            );
            ui.checkbox(&mut packs.unity_builtin, KIT_BUILTIN);
            ui.checkbox(&mut packs.unity_urp, KIT_URP)
                .on_hover_text("For URP's Full Screen Pass Renderer Feature (URP 14 and later)");
            ui.checkbox(&mut packs.unity_hdrp, KIT_HDRP)
                .on_hover_text("For HDRP's Fullscreen Custom Pass (HDRP 14 and later)");
            ui.checkbox(&mut packs.godot, KIT_GODOT);
            ui.checkbox(&mut packs.touchdesigner, KIT_TOUCHDESIGNER)
                .on_hover_text(
                    "A script to paste into a Text DAT: it sends your picture to the wall and \
                     brings the beat, hands and controllers in",
                );
            room_pictures(ui, &mut packs, &scans);
            ui.add_space(6.0);
            roles(ui, editor);
            ui.add_space(8.0);
            if asking != Asking::No && packs.room_photo {
                let answer = photo_question(ui, asking == Asking::Begins);
                asking = Asking::Shown;
                if let Some(yes) = answer {
                    packs.room_photo = yes;
                    actions.export_game_kit = Some(packs);
                    asking = Asking::No;
                }
                return;
            }
            asking = Asking::No;
            ui.horizontal(|ui| {
                if crate::theme::primary_button(ui, KIT_EXPORT).clicked() {
                    if packs.room_photo {
                        asking = Asking::Begins;
                    } else {
                        actions.export_game_kit = Some(packs);
                    }
                }
                if ui.button(KIT_CLOSE).clicked() {
                    close = true;
                }
            });
        });
    ctx.data_mut(|d| d.insert_temp(asking_id(), asking));
    if close || modal.should_close() {
        state.game_kit = None;
    } else if state.game_kit.is_some() {
        state.game_kit = Some(packs);
    }
}

/// The two pictures of the room, or why the scan does not give them.
fn room_pictures(ui: &mut egui::Ui, packs: &mut KitPacks, scans: &[RoomScan]) {
    let (photo, depth) = (no_photo(scans), no_depth(scans));
    let rows = [
        (
            &mut packs.room_depth,
            &depth,
            KIT_DEPTH,
            "Grey shows how far each thing stands out from the wall. From the last scan.",
        ),
        (&mut packs.room_photo, &photo, KIT_PHOTO, PHOTO_HINT),
    ];
    for (on, refused, label, hint) in rows {
        *on &= refused.is_none();
        ui.add_enabled(refused.is_none(), egui::Checkbox::new(on, label))
            .on_hover_text(hint)
            .on_disabled_hover_text(refused.as_deref().unwrap_or_default());
    }
    if let Some(why) = photo.or(depth) {
        ui.label(RichText::new(why).weak().small());
    }
    if scans.iter().any(|s| s.depth == Room3d::Working) {
        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }
}

/// Asks before the photo of somebody's room goes into a folder they may pass on: `Some(true)`
/// puts it in, `Some(false)` exports without it. No has the keyboard when it `begins`. A yes
/// is a person's alone: the lab, or a phone that has the pointer, is refused.
fn photo_question(ui: &mut egui::Ui, begins: bool) -> Option<bool> {
    let mut answer = None;
    ui.label(RichText::new(KIT_PHOTO_ASK).family(crate::theme::strong_family()));
    ui.label(PHOTO_HINT);
    ui.horizontal(|ui| {
        let no = crate::theme::primary_button(ui, KIT_PHOTO_NO);
        if begins {
            no.request_focus();
        }
        if no.clicked() {
            answer = Some(false);
        }
        if ui.button(KIT_PHOTO_YES).clicked() && !refuse_all_but_a_person(ui.ctx()) {
            answer = Some(true);
        }
    });
    answer
}

/// A role menu for each surface: what the game treats it as.
fn roles(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.label(RichText::new("Surface roles").family(crate::theme::strong_family()));
    ui.label(
        RichText::new("A door unlocks, a portal warps, a floor is walked on: give each surface the role your game needs.")
            .weak()
            .small(),
    );
    let ids: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    egui::ScrollArea::vertical()
        .max_height(220.0)
        .show(ui, |ui| {
            for id in &ids {
                role_menu(ui, editor, id);
            }
        });
}

/// One surface's role menu.
fn role_menu(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let chosen = editor.project.game.surface_roles.get(id).cloned();
    let shown = chosen.clone().unwrap_or_else(|| auto_text(id));
    let mut pick: Option<Option<String>> = None;
    egui::ComboBox::from_label(role_label(id))
        .selected_text(shown)
        .width(150.0)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(chosen.is_none(), auto_text(id))
                .clicked()
            {
                pick = Some(None);
            }
            for role in SURFACE_ROLES {
                let on = chosen.as_deref() == Some(role);
                if ui.selectable_label(on, role).clicked() {
                    pick = Some(Some(role.to_string()));
                }
            }
        });
    if let Some(role) = pick {
        editor.game_settings(|g| g.set_surface_role(id, role.as_deref()));
    }
}
