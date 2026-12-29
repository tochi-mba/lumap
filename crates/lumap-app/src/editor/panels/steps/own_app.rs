//! "Make your own app" in the Library's **Wall apps** section: a starting point, then one
//! sentence whose gaps are menus (no score and no winner), mirroring `own_game.rs`.

use crate::editor::panels::{draft_field, PanelState};
use crate::editor::Editor;
use eframe::egui::{self, RichText};
use lumap_core::own_app::{
    read_own_apps, write_own_apps, AppDoes, AppVerb, AppWhere, AppWho, OwnApp,
};
use lumap_core::project::CameraRole;

/// The fold with the Wall apps somebody made.
pub const MAKE_YOUR_OWN_APP: &str = "Make your own app";
/// The menu of starter apps to begin with.
pub const START_FROM: &str = "Start from";
/// Saves the current app with the show.
pub const KEEP_THIS_APP: &str = "Keep this app";
/// Removes the app from the show in one undo step.
pub const REMOVE_THIS_APP: &str = "Remove this app";

fn draft_id() -> egui::Id {
    egui::Id::unique("lumap-own-app-draft")
}

/// Renders the collapsible **Make your own app** sentence builder in the Library.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
    let has_camera = editor.project.camera.camera_for(CameraRole::Main).is_some();
    let has_pad = !editor.game.pads.pads.is_empty();
    let header = egui::CollapsingHeader::new(MAKE_YOUR_OWN_APP)
        .id_salt("lumap-own-app")
        .show(ui, |ui| {
            let mut app = ui
                .data(|d| d.get_temp::<OwnApp>(draft_id()))
                .or_else(|| OwnApp::starting_points().into_iter().next())
                .unwrap_or_else(|| OwnApp {
                    name: "Endless canvas".into(),
                    who: AppWho::Hand,
                    verb: AppVerb::DrawsOn,
                    place: AppWhere::Anywhere,
                    does: AppDoes::DrawLine,
                });
            let saved = read_own_apps(&editor.project.extra);
            ui.horizontal_wrapped(|ui| {
                ui.menu_button(START_FROM, |ui| {
                    for starter in OwnApp::starting_points() {
                        if ui
                            .button(&starter.name)
                            .on_hover_text(starter.sentence())
                            .clicked()
                        {
                            app = starter;
                            ui.close();
                        }
                    }
                });
                if !saved.is_empty() {
                    egui::ComboBox::from_id_salt("lumap-own-app-saved")
                        .selected_text("Kept apps")
                        .show_ui(ui, |ui| {
                            for item in &saved {
                                if ui.button(&item.name).clicked() {
                                    app = item.clone();
                                }
                            }
                        });
                }
            });
            app_name_row(ui, state, &mut app);
            sentence_row(ui, &mut app, has_camera, has_pad);
            if let Some(why) = app.problem() {
                ui.colored_label(crate::theme::WARNING, why);
            } else {
                ui.label(RichText::new(app.sentence()).weak().small());
            }
            if app.needs_clap_safety_cap() {
                ui.label(
                    RichText::new(
                        "Clap colour changes are held to 3 a second and never full white.",
                    )
                    .weak()
                    .small(),
                );
            }
            buttons(ui, editor, &app, &saved);
            ui.data_mut(|d| d.insert_temp(draft_id(), app));
        });
    crate::editor::panels::with_term_description(header.header_response, MAKE_YOUR_OWN_APP);
}

fn app_name_row(ui: &mut egui::Ui, state: &mut PanelState, app: &mut OwnApp) {
    ui.horizontal(|ui| {
        let lbl = ui.label("Name it");
        let (field, typed) = draft_field(
            ui,
            &mut state.draft,
            "own-app-name",
            &app.name,
            160.0,
            &app.default_name(),
        );
        field.labelled_by(lbl.id);
        if let Some(name) = typed.filter(|n| !n.trim().is_empty()) {
            app.name = name.trim().to_string();
        }
    });
}

fn sentence_row(ui: &mut egui::Ui, app: &mut OwnApp, has_camera: bool, has_pad: bool) {
    ui.horizontal_wrapped(|ui| {
        let who_lbl = ui.label("When");
        let who_text = who_display(app.who, has_camera, has_pad);
        egui::ComboBox::from_id_salt("lumap-own-app-who")
            .selected_text(who_text)
            .show_ui(ui, |ui| {
                for &w in &AppWho::ALL {
                    ui.selectable_value(&mut app.who, w, who_display(w, has_camera, has_pad));
                }
            })
            .response
            .labelled_by(who_lbl.id);
        gap(ui, "verb", "", &mut app.verb, &AppVerb::ALL, AppVerb::label);
        gap(
            ui,
            "place",
            "",
            &mut app.place,
            &AppWhere::ALL,
            AppWhere::label,
        );
        gap(
            ui,
            "does",
            ",",
            &mut app.does,
            &AppDoes::ALL,
            AppDoes::label,
        );
    });
}

fn who_display(who: AppWho, has_camera: bool, has_pad: bool) -> String {
    match who {
        AppWho::Hand if !has_camera => format!("{} (needs the camera)", who.label()),
        AppWho::TwoHands if !has_camera => format!("{} (needs the camera)", who.label()),
        AppWho::Controller if !has_pad => format!("{} (none connected)", who.label()),
        _ => who.label().to_string(),
    }
}

fn gap<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    salt: &str,
    before: &str,
    now: &mut T,
    all: &[T],
    words: fn(T) -> &'static str,
) {
    let lbl = if before.is_empty() {
        None
    } else {
        Some(ui.label(before).id)
    };
    let resp = egui::ComboBox::from_id_salt(("lumap-own-app-gap", salt))
        .selected_text(words(*now))
        .show_ui(ui, |ui| {
            for &choice in all {
                ui.selectable_value(now, choice, words(choice));
            }
        })
        .response;
    if let Some(id) = lbl {
        resp.labelled_by(id);
    } else {
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, salt));
    }
}

fn buttons(ui: &mut egui::Ui, editor: &mut Editor, app: &OwnApp, saved: &[OwnApp]) {
    let valid = app.problem().is_none();
    let exists = saved.iter().any(|s| s.name == app.name);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(valid, egui::Button::new(KEEP_THIS_APP))
            .on_disabled_hover_text("Fix the sentence before keeping this app")
            .clicked()
        {
            let next_app = app.clone();
            let _ = editor.edit(|p| {
                let mut list = read_own_apps(&p.extra);
                if let Some(slot) = list.iter_mut().find(|s| s.name == next_app.name) {
                    *slot = next_app;
                } else {
                    list.push(next_app);
                }
                write_own_apps(&mut p.extra, &list);
                true
            });
            editor.status = format!("Kept Wall app \"{}\".", app.name);
        }
        if exists && ui.button(REMOVE_THIS_APP).clicked() {
            let target = app.name.clone();
            let _ = editor.edit(|p| {
                let mut list = read_own_apps(&p.extra);
                let before = list.len();
                list.retain(|s| s.name != target);
                if list.len() == before {
                    return false;
                }
                write_own_apps(&mut p.extra, &list);
                true
            });
            editor.status = format!("Removed Wall app \"{target}\".");
        }
    });
}
