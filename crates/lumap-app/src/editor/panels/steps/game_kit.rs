//! The Complete Game Kit dialog: which engine packs to write beside `stage.json`, the role a
//! game gives each surface, and the folder it all goes to.

#[path = "film_kit.rs"]
pub mod film_kit;

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::game::{infer_surface_role, SURFACE_ROLES};
use lumap_session::stage_kit::KitPacks;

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
/// Asks for the folder and writes the kit.
pub const KIT_EXPORT: &str = "Choose a folder and export the kit";
/// Closes the dialog.
pub const KIT_CLOSE: &str = "Close the kit dialog";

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
            ui.add_space(6.0);
            roles(ui, editor);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if crate::theme::primary_button(ui, KIT_EXPORT).clicked() {
                    actions.export_game_kit = Some(packs);
                }
                if ui.button(KIT_CLOSE).clicked() {
                    close = true;
                }
            });
        });
    if close || modal.should_close() {
        state.game_kit = None;
    } else if state.game_kit.is_some() {
        state.game_kit = Some(packs);
    }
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::ui_tests::{click, harness, settings_guard, settle, workspace, FakeDialogs};
    use egui_kittest::kittest::NodeT;
    use lumap_core::project::demo_project;

    fn scan_with_depth() -> lumap_session::scan::ScanData {
        use lumap_vision::depth::{CameraPose, StereoRoomCloud};
        use lumap_vision::stereo_pose::{StereoPose, StereoRoom};

        let scan = lumap_session::scan::leaning_scan("left");
        let (w, h) = (16u32, 9u32);
        let points = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| {
                let z = if x >= 8 && (2..7).contains(&y) { 2.0 } else { 3.0 };
                Some([(f64::from(x) - 8.0) * 0.1, (f64::from(y) - 4.5) * 0.1, z])
            })
            .collect();
        let pose = CameraPose {
            origin: [0.0, 0.0, 0.0],
            right: [1.0, 0.0, 0.0],
            down: [0.0, -1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fx: 100.0,
            fy: 100.0,
            cx: 8.0,
            cy: 4.5,
            lens: None,
        };
        scan.set_room3d_for_test(StereoRoom {
            pose: StereoPose {
                a: pose,
                b: CameraPose {
                    origin: [0.5, 0.0, 0.0],
                    ..pose
                },
                error_px: 0.1,
            },
            cloud: StereoRoomCloud {
                width: w,
                height: h,
                points,
            },
            metres: None,
        });
        scan
    }

    #[test]
    fn the_photo_of_the_room_is_asked_about_and_no_leaves_it_out_of_the_kit() {
        let _settings = settings_guard();
        let root = tempfile::tempdir().unwrap();
        let mut h = harness(Editor::new(demo_project(), None));
        workspace(&mut h, "Interactive");
        if h.query_by_label(super::super::game::SPOUT_TOGGLE).is_none() {
            click(&mut h, super::super::game::DEV_SECTION);
        }

        // No scan: both checkboxes are disabled and say "Scan the room first".
        click(&mut h, GAME_KIT);
        assert!(h.query_by_label(KIT_NO_SCAN).is_some());
        assert!(h.get_by_label(KIT_DEPTH).accesskit_node().is_disabled());
        assert!(h.get_by_label(KIT_ROOM_PHOTO).accesskit_node().is_disabled());
        click(&mut h, KIT_CLOSE);

        // Single-view scan: depth disabled with honest note, room photo enabled.
        h.state_mut()
            .editor
            .scans
            .put(lumap_session::scan::leaning_scan("left"));
        click(&mut h, GAME_KIT);
        assert!(h.get_by_label(KIT_DEPTH).accesskit_node().is_disabled());
        assert!(!h.get_by_label(KIT_ROOM_PHOTO).accesskit_node().is_disabled());
        assert!(h
            .query_by_label_contains("This scan has no depth.")
            .is_some());
        click(&mut h, KIT_CLOSE);

        // Depth-bearing scan: both enabled and start unticked every time.
        h.state_mut().editor.scans.put(scan_with_depth());
        let no_dir = root.path().join("no-photo");
        h.state_mut().panels.dialogs = Box::new(FakeDialogs {
            folder: Some(no_dir.clone()),
            ..FakeDialogs::default()
        });
        click(&mut h, GAME_KIT);
        assert!(!h.state().panels.game_kit.unwrap().depth);
        assert!(!h.state().panels.game_kit.unwrap().room_photo);
        click(&mut h, KIT_ROOM_PHOTO);
        click(&mut h, KIT_EXPORT);
        assert!(h.query_by_label(KIT_PHOTO_ASK_TITLE).is_some());
        assert!(!no_dir.join("room.jpg").exists());
        click(&mut h, KIT_PHOTO_NO);
        assert!(no_dir.join("stage.json").is_file());
        assert!(!no_dir.join("room.jpg").exists());

        // Confirming Put it in writes both depth.png and room.jpg.
        let yes_dir = root.path().join("with-both");
        h.state_mut().panels.dialogs = Box::new(FakeDialogs {
            folder: Some(yes_dir.clone()),
            ..FakeDialogs::default()
        });
        click(&mut h, GAME_KIT);
        assert!(!h.state().panels.game_kit.unwrap().depth);
        assert!(!h.state().panels.game_kit.unwrap().room_photo);
        click(&mut h, KIT_DEPTH);
        click(&mut h, KIT_ROOM_PHOTO);
        click(&mut h, KIT_EXPORT);
        click(&mut h, KIT_PHOTO_YES);
        assert!(yes_dir.join("depth.png").is_file());
        assert!(yes_dir.join("room.jpg").is_file());
        assert!(h.query_by_label_contains("with the depth picture").is_some());
        assert!(h.query_by_label_contains("with the room's photo").is_some());

        // Pressing Enter defaults to Leave it out.
        let enter_dir = root.path().join("enter-no");
        h.state_mut().panels.dialogs = Box::new(FakeDialogs {
            folder: Some(enter_dir.clone()),
            ..FakeDialogs::default()
        });
        click(&mut h, GAME_KIT);
        click(&mut h, KIT_ROOM_PHOTO);
        click(&mut h, KIT_EXPORT);
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        assert!(enter_dir.join("stage.json").is_file());
        assert!(!enter_dir.join("room.jpg").exists());
    }
}
