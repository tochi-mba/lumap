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

const KIT_DEPTH: &str = "Include the depth picture";
const KIT_ROOM_PHOTO: &str = "Include the room's photo";
const KIT_NO_SCAN: &str = "Scan the room first";
const KIT_PHOTO_ASK_TITLE: &str = "Put the room's photo in the kit?";
const KIT_PHOTO_NO: &str = "Leave it out";
const KIT_PHOTO_YES: &str = "Put it in";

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
    let confirmation = egui::Id::unique("lumap-game-kit-confirm-photo");
    if ctx.data(|data| data.get_temp::<bool>(confirmation).unwrap_or(false)) {
        if let Some(include) = confirm_photo(ctx) {
            ctx.data_mut(|data| data.remove::<bool>(confirmation));
            packs.room_photo &= include && editor.primary_scan_for_kit().is_some();
            actions.export_game_kit = Some(packs);
            state.game_kit = None;
        }
        return;
    }
    let depth_note = editor.game_kit_depth_note();
    let has_scan = editor.primary_scan_for_kit().is_some();
    packs.depth &= depth_note.is_none();
    packs.room_photo &= has_scan;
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
            let depth_why = if has_scan {
                depth_note.as_deref().unwrap_or(KIT_NO_SCAN)
            } else {
                KIT_NO_SCAN
            };
            ui.add_enabled(
                depth_note.is_none(),
                egui::Checkbox::new(&mut packs.depth, KIT_DEPTH),
            )
            .on_disabled_hover_text(depth_why);
            ui.add_enabled(
                has_scan,
                egui::Checkbox::new(&mut packs.room_photo, KIT_ROOM_PHOTO),
            )
            .on_disabled_hover_text(KIT_NO_SCAN);
            if let Some(note) = depth_note.as_deref() {
                ui.label(if has_scan { note } else { KIT_NO_SCAN });
            }
            roles(ui, editor);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if crate::theme::primary_button(ui, KIT_EXPORT).clicked() {
                    if packs.room_photo {
                        ctx.data_mut(|data| data.insert_temp(confirmation, true));
                        ctx.request_repaint();
                    } else {
                        actions.export_game_kit = Some(packs);
                        close = true;
                    }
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

fn confirm_photo(ctx: &egui::Context) -> Option<bool> {
    let mut choice = None;
    let modal = egui::Modal::new(egui::Id::unique("lumap-game-kit-room-photo"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.heading(KIT_PHOTO_ASK_TITLE);
            ui.label("Anyone you share the kit with can see the photo.");
            ui.horizontal(|ui| {
                if ui.button(KIT_PHOTO_NO).clicked()
                    || ui.input_mut(|input| {
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    })
                {
                    choice = Some(false);
                } else if ui.button(KIT_PHOTO_YES).clicked() {
                    choice = Some(true);
                }
            });
        });
    if modal.should_close() {
        return Some(false);
    }
    choice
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
        .max_height(160.0)
        .auto_shrink([false, true])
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
    use egui_kittest::kittest::{NodeT, Queryable};
    use lumap_core::project::demo_project;

    fn scan_with_depth() -> lumap_session::scan::ScanData {
        use lumap_vision::depth::{CameraPose, StereoRoomCloud};
        use lumap_vision::stereo_pose::{StereoPose, StereoRoom};

        let scan = lumap_session::scan::leaning_scan("left");
        let (w, h) = (16u32, 9u32);
        let points = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| {
                let z = if x >= 8 && (2..7).contains(&y) {
                    2.0
                } else {
                    3.0
                };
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

    struct KitHarnessState {
        editor: Editor,
        panels: PanelState,
        last_export: Option<KitPacks>,
    }

    fn run_kit(st: KitHarnessState) -> egui_kittest::Harness<'static, KitHarnessState> {
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(640.0, 720.0))
            .build_ui_state(
                |ui, s: &mut KitHarnessState| {
                    let ctx = ui.ctx();
                    if ctx.cumulative_frame_nr() == 0 {
                        crate::theme::apply(ctx);
                    }
                    let mut actions = Actions::default();
                    dialog(ctx, &mut s.editor, &mut s.panels, &mut actions);
                    if let Some(packs) = actions.export_game_kit {
                        s.last_export = Some(packs);
                        s.panels.game_kit = None;
                    }
                },
                st,
            );
        h.run_steps(2);
        h
    }

    #[test]
    fn the_photo_of_the_room_is_asked_about_and_no_leaves_it_out_of_the_kit() {
        let root = tempfile::tempdir().unwrap();

        // No scan: both checkboxes disabled and say "Scan the room first".
        let mut h = run_kit(KitHarnessState {
            editor: Editor::new(demo_project(), None),
            panels: PanelState {
                game_kit: Some(KitPacks::ALL),
                ..PanelState::default()
            },
            last_export: None,
        });
        assert!(h.query_by_label(KIT_NO_SCAN).is_some());
        assert!(h.get_by_label(KIT_DEPTH).accesskit_node().is_disabled());
        assert!(h
            .get_by_label(KIT_ROOM_PHOTO)
            .accesskit_node()
            .is_disabled());

        // Single-view scan: depth disabled with honest note, photo enabled.
        h.state_mut()
            .editor
            .scans
            .put(lumap_session::scan::leaning_scan("left"));
        h.run_steps(2);
        assert!(h.get_by_label(KIT_DEPTH).accesskit_node().is_disabled());
        assert!(!h
            .get_by_label(KIT_ROOM_PHOTO)
            .accesskit_node()
            .is_disabled());
        assert!(h
            .query_by_label_contains("This scan has no depth.")
            .is_some());

        // Depth-bearing scan: both enabled and start unticked.
        h.state_mut().editor.scans.put(scan_with_depth());
        h.run_steps(2);
        assert!(!h.get_by_label(KIT_DEPTH).accesskit_node().is_disabled());
        assert!(!h.state().panels.game_kit.unwrap().depth);
        assert!(!h.state().panels.game_kit.unwrap().room_photo);

        // Ticking photo asks once more; Leave it out exports with room_photo = false.
        h.get_by_label(KIT_ROOM_PHOTO).click();
        h.run_steps(2);
        h.get_by_label(KIT_EXPORT).click();
        h.run_steps(3);
        assert!(h.query_by_label(KIT_PHOTO_ASK_TITLE).is_some());
        assert!(h.state().last_export.is_none());
        h.get_by_label(KIT_PHOTO_NO).click();
        h.run_steps(2);
        let no_packs = h.state().last_export.unwrap();
        assert!(!no_packs.room_photo);
        let no_dir = root.path().join("no-photo");
        let rep_no = h
            .state_mut()
            .editor
            .export_game_kit(&no_dir, no_packs)
            .unwrap();
        assert!(no_dir.join("stage.json").is_file());
        assert!(!no_dir.join("room.jpg").exists());
        assert!(!rep_no.wrote_room_photo);

        // Reopen, tick both, confirm Put it in -> both depth.png and room.jpg written.
        h.state_mut().last_export = None;
        h.state_mut().panels.game_kit = Some(KitPacks::ALL);
        h.run_steps(2);
        h.get_by_label(KIT_DEPTH).click();
        h.get_by_label(KIT_ROOM_PHOTO).click();
        h.run_steps(2);
        h.get_by_label(KIT_EXPORT).click();
        h.run_steps(3);
        h.get_by_label(KIT_PHOTO_YES).click();
        h.run_steps(2);
        let yes_packs = h.state().last_export.unwrap();
        assert!(yes_packs.depth && yes_packs.room_photo);
        let yes_dir = root.path().join("with-both");
        let rep_yes = h
            .state_mut()
            .editor
            .export_game_kit(&yes_dir, yes_packs)
            .unwrap();
        assert!(rep_yes.wrote_depth && rep_yes.wrote_room_photo);
        assert!(yes_dir.join("depth.png").is_file());
        assert!(yes_dir.join("room.jpg").is_file());
        let json = std::fs::read_to_string(yes_dir.join("stage.json")).unwrap();
        let parsed: lumap_core::game::StageKit = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.depth_size, Some([16, 9]));
        assert!(h
            .state()
            .editor
            .game
            .dev
            .last_export_note
            .contains("with the depth picture"));
        assert!(h
            .state()
            .editor
            .game
            .dev
            .last_export_note
            .contains("with the room's photo"));
    }

    #[test]
    fn enter_on_room_photo_confirmation_defaults_to_leave_it_out() {
        let mut h = run_kit(KitHarnessState {
            editor: Editor::new(demo_project(), None),
            panels: PanelState {
                game_kit: Some(KitPacks::ALL),
                ..PanelState::default()
            },
            last_export: None,
        });
        h.state_mut().editor.scans.put(scan_with_depth());
        h.run_steps(2);
        h.get_by_label(KIT_ROOM_PHOTO).click();
        h.run_steps(2);
        h.get_by_label(KIT_EXPORT).click();
        h.run_steps(3);
        assert!(h.query_by_label(KIT_PHOTO_ASK_TITLE).is_some());
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert!(!h.state().last_export.unwrap().room_photo);
    }
}
