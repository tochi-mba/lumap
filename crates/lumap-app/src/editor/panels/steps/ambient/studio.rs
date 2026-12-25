//! The room's one switch and the Atmosphere cards: at the top of the Ambient workspace, and
//! (with the scene's theme) on Perform and the LIVE LOCK console, where they work live.

use crate::editor::panels::missing::{self, Step};
use crate::editor::panels::Actions;
use crate::editor::state::ambient::AmbientPreset;
use crate::editor::state::ambient_studio::RoomMode;
use crate::editor::Editor;
use eframe::egui::{self, RichText};
use lumap_core::style_pack::StylePack;

/// The accessible name of the switch's place for `mode`.
fn room_switch_name(mode: RoomMode) -> String {
    format!("Room: {}", mode.label())
}

/// The room's one switch: On Now, Auto Between Shows, Off.
pub(super) fn room_switch(ui: &mut egui::Ui, editor: &mut Editor) {
    let now = editor.room_mode();
    let drawable = editor.current_ambient_drawable();
    let nothing = if editor.project.ambient.pieces.is_empty() {
        "Add a piece below, or pick an atmosphere, so there is something to show."
    } else {
        "No piece is due at this hour, or the ambient brightness is at 0%."
    };
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Room").strong());
        for mode in RoomMode::ALL {
            let on = now == mode;
            let usable = mode != RoomMode::OnNow || drawable || on;
            let r = ui
                .add_enabled(usable, egui::Button::selectable(on, mode.label()))
                .on_hover_text(mode.hint())
                .on_disabled_hover_text(nothing);
            let name = room_switch_name(mode);
            r.widget_info(move || {
                egui::WidgetInfo::selected(egui::Role::Button, usable, on, name.clone())
            });
            if r.clicked() {
                chosen = Some(mode);
            }
        }
    });
    if let Some(mode) = chosen {
        editor.set_room_mode(mode);
    }
    if let Some(why) = editor.clock_trouble() {
        ui.label(RichText::new(why).small().color(crate::theme::MUTED));
    }
    if let Some(why) = editor.ambient_dark_because() {
        ui.label(RichText::new(why).small().color(crate::theme::MUTED))
            .on_hover_text("Off brings the show's picture back.");
    }
    super::quiet::line(ui, editor);
    super::notices::missed(ui, editor);
    super::presence::override_line(ui, editor);
}

/// The step "On Now" waits for, once there is a surface to put a piece on.
const ADD_CLOCK: (&str, &str, &str) = (
    "There is nothing to show yet.",
    "Add a clock",
    "Adds a clock with hands to your first surface. Undo takes it out again.",
);

/// Under the switch on the Ambient card, while the room has no piece: the way to a first one.
pub(super) fn first_piece(ui: &mut egui::Ui, editor: &mut Editor) {
    const AIM: &str = "have something to show";
    if !editor.project.ambient.pieces.is_empty() {
        return;
    }
    let Some(surface) = editor.project.surfaces.first().map(|s| s.id.clone()) else {
        missing::row(ui, editor, Step::for_surface(editor), AIM, Vec::new());
        return;
    };
    if missing::fix_unless(ui, missing::in_show(editor), ADD_CLOCK, AIM) {
        let clock = super::choices(editor).swap_remove(0).1;
        super::ambient_put(editor, surface, clock);
    }
}

/// The Atmosphere cards: each a whole scene in one click.
pub(super) fn atmospheres(ui: &mut egui::Ui, actions: &mut Actions) {
    ui.label(RichText::new("Atmosphere").weak().small());
    let width = ((ui.available_width() - 6.0) / 2.0).max(80.0);
    egui::Grid::new("lumap-ambient-atmospheres")
        .num_columns(2)
        .spacing([6.0, 6.0])
        .show(ui, |ui| {
            for (i, preset) in AmbientPreset::ALL.into_iter().enumerate() {
                card(ui, preset, width, actions);
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
}

/// One Atmosphere card: its name as the button, and what it brings.
fn card(ui: &mut egui::Ui, preset: AmbientPreset, width: f32, actions: &mut Actions) {
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            // The grid lays its cells out from left to right: without this the words would stand
            // beside the name, in whatever width it leaves them.
            ui.vertical(|ui| {
                // The frame adds its margin (6 a side) and its line (1 a side) to this: a card is
                // `width` wide, so two and the gap fit the panel exactly. Two pixels more each and
                // the grid was wider than its panel, which then grew a little every frame and
                // moved everything under the pointer.
                ui.set_width(width - 14.0);
                // Preview the recipe's actual lamp colour without sending anything to a device.
                let [red, green, blue] = preset.lamp();
                let (swatch, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 5.0),
                    egui::Sense::hover(),
                );
                ui.painter()
                    .rect_filled(swatch, 2.5, egui::Color32::from_rgb(red, green, blue));
                if ui
                    .add(egui::Button::new(preset.label()).wrap())
                    .on_hover_text(format!(
                        "{} Lays the pieces out so they never overlap, holds the room lamp at its \
                     shade and plays its sound. One undo step; works live.",
                        preset.blurb()
                    ))
                    .clicked()
                {
                    actions.ambient_preset = Some(preset);
                }
                ui.add(egui::Label::new(RichText::new(preset.blurb()).weak().small()).wrap());
            });
        });
}

/// The scene's theme (its style pack): the menu on Perform and the LIVE LOCK console.
fn theme(ui: &mut egui::Ui, editor: &mut Editor) {
    let mut pack = editor.project.ambient.style_pack;
    let label = ui.label(RichText::new("Style").weak().small());
    egui::ComboBox::from_id_salt("lumap-live-ambient-theme")
        .selected_text(pack.map_or("Default", StylePack::label))
        .width(110.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut pack, None, "Default");
            for sp in StylePack::ALL {
                ui.selectable_value(&mut pack, Some(sp), sp.label());
            }
        })
        .response
        .on_hover_text("How the ambient scene's clocks and panels are drawn.")
        .labelled_by(label.id);
    if pack != editor.project.ambient.style_pack {
        editor.ambient_settings(|a| a.style_pack = pack);
    }
}

/// What a running room needs at hand: its switch and sound, Room Mode quick toggles
/// (wind-down & follower pin), the atmospheres as buttons, its theme and (with `brightness`)
/// its brightness. Everything here works live.
pub fn live_room(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions, brightness: bool) {
    room_switch(ui, editor);
    super::sound_toggle(ui, editor);
    super::health::trouble(ui, &editor.room_health());
    live_room_quick_toggles(ui, editor);
    ui.horizontal_wrapped(|ui| {
        for preset in AmbientPreset::ALL {
            let r = ui
                .small_button(preset.label())
                .on_hover_text(preset.blurb());
            let name = format!("Atmosphere {}", preset.label());
            r.widget_info(move || {
                egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone())
            });
            if r.clicked() {
                actions.ambient_preset = Some(preset);
            }
        }
    });
    ui.horizontal_wrapped(|ui| theme(ui, editor));
    if !brightness {
        return;
    }
    let mut pct = (editor.project.ambient.level * 100.0).round();
    ui.horizontal(|ui| {
        let label = ui.label(RichText::new("Ambient brightness").weak().small());
        let r = ui
            .add(
                egui::Slider::new(&mut pct, 0.0..=100.0)
                    .suffix("%")
                    .fixed_decimals(0),
            )
            .labelled_by(label.id)
            .on_hover_text("How bright the whole ambient scene is.");
        crate::editor::panels::param_menu::param_menu(
            &r,
            editor,
            "/ambient/level",
            Some((0.0, 1.0)),
            crate::editor::panels::steps::surface_values::percent_text,
        );
        if crate::editor::panels::param_menu::moved(&r) {
            editor.ambient_settings_live(false, |a| a.level = pct / 100.0);
        }
        if r.drag_stopped() || (r.changed() && !r.dragged()) {
            editor.commit();
            editor.keep_room_ambient();
        }
    });
}

/// The room's ambient controls on Perform, folded under one header so the cues keep the room.
pub fn perform_room(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    let section = egui::CollapsingHeader::new("Room ambient")
        .id_salt("lumap-perform-room-ambient")
        .default_open(false)
        .show(ui, |ui| live_room(ui, editor, actions, true));
    crate::editor::panels::with_term_description(section.header_response, "Room ambient");
}

fn live_room_quick_toggles(ui: &mut egui::Ui, editor: &mut Editor) {
    super::notices::friends(ui, editor);
    ui.horizontal_wrapped(|ui| {
        let mut night_on = editor.project.night_mode.enabled;
        if crate::theme::toggle(ui, &mut night_on, "Evening wind-down")
            .on_hover_text(
                "Shift walls to warm amber and cap peak brightness for comfortable late-night viewing.",
            )
            .changed()
        {
            editor.set_night_mode(night_on);
        }
        if editor.night_status().asleep
            && crate::theme::primary_button(ui, "Wake room")
                .on_hover_text("Bring the room smoothly out of sleep blackout.")
                .clicked()
        {
            let now = editor.sources.time();
            editor.wake_from_sleep(now);
        }
        let mut grab_on = editor.grab_config().enabled;
        if crate::theme::toggle(ui, &mut grab_on, "Grab & move in the room")
            .on_hover_text(
                "Pick up live followers or widgets with a hand pinch or controller and snap onto \
                 another wall (auto-pauses during shows).",
            )
            .changed()
        {
            editor.set_grab_enabled(grab_on);
        }
        let mut focus_on = editor.is_focus_active();
        if crate::theme::toggle(ui, &mut focus_on, "Focus / Do Not Disturb")
            .on_hover_text(
                "Freeze follower swaps, mute companion speech and chimes, and soften wall alerts.",
            )
            .changed()
        {
            editor.set_focus_enabled(focus_on);
        }
        if !editor.project.followers.slots.is_empty() {
            let pinned = editor.any_follower_pinned();
            let (label, tone, tip) = if pinned {
                (
                    "Pinned here",
                    crate::theme::PillTone::Warning,
                    "Followers are locked on their walls. Click to resume following.",
                )
            } else {
                (
                    "Following",
                    crate::theme::PillTone::Signal,
                    "Followers glide across walls as you move. Click to lock them in place.",
                )
            };
            if crate::theme::interactive_pill(ui, label, tone)
                .on_hover_text(tip)
                .clicked()
            {
                if pinned {
                    editor.unpin_all_followers();
                } else {
                    editor.pin_all_followers_here();
                }
            }
        }
    });
}
