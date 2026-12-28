//! The right-click menu every parameter control shares: reset it to its default, tie a MIDI
//! control or a camera zone or gesture to it, forget those ties, and copy its OSC address.
//! One helper, [`param_menu`], that a slider or a toggle calls with its response and its
//! parameter address; the top bar's Blackout button and output pill have menus of their own.
//!
//! Every item is named apart from the buttons on screen with it (the MIDI chip is "MIDI",
//! Watch's camera learn buttons are "Learn as fader" and "Cancel camera learn").

use super::super::Editor;
use super::Actions;
use eframe::egui;
use lumap_core::blend::EdgeBlend;
use lumap_core::midimap::MidiMode;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::fit::FOCUS;
use lumap_core::project::{ColorAdjust, Fit, Project, SourceKind};
use lumap_session::plain_words;
use std::time::Instant;

pub mod colour;
pub(in crate::editor::panels) use colour::colour_menu;

/// Arms MIDI learn for the parameter.
pub const MIDI_LEARN: &str = "MIDI Learn";
/// Stops waiting for a MIDI control, once armed.
pub const STOP_MIDI_LEARN: &str = "Stop MIDI Learn";
/// Arms camera learn for the parameter.
pub const CAMERA_LEARN: &str = "Camera Learn (zone / gesture)";
/// Stops waiting for a camera zone or gesture, once armed.
pub const STOP_CAMERA_LEARN: &str = "Stop Camera Learn";
/// Copies the parameter's OSC address.
pub const COPY_OSC: &str = "Copy OSC path";
/// Opens the docs page for this parameter.
pub const HELP_FOR_THIS: &str = "Help for this";
/// Sets Master to nothing at once: every projector black, Blackout untouched.
pub const MASTER_TO_BLACK: &str = "Master to 0% (black)";
/// Starts Master down to black over a few seconds.
pub const FADE_TO_BLACK: &str = "Fade master to black";
/// Starts Master back up to where the last fade to black left it.
pub const FADE_BACK: &str = "Fade master back";
/// Why "Fade master to black" is greyed out.
pub const BLACK_ALREADY: &str = "Master is at 0% already.";
/// Why "Fade master back" is greyed out.
pub const BACK_ALREADY: &str = "Master is where it was before it faded to black.";
/// Blackout's menu: the same as pressing it.
pub const TOGGLE_BLACKOUT: &str = "Toggle blackout (B)";
/// Opens every projector window that has a display.
pub const OPEN_PLACED: &str = "Open all placed windows";
/// Flashes every projector's name.
pub const IDENTIFY_ALL: &str = "Identify all";
/// Opens the Stage view.
pub const STAGE_LAYOUT: &str = "Stage Layout";

/// Why Reset is greyed out when the value is already its default.
pub const AT_DEFAULT: &str = "It is at its default already.";
/// Why Reset is greyed out when lumap knows no default for this parameter.
pub const NO_DEFAULT: &str = "This parameter has no single default to go back to.";
/// Why the learn and clear items are greyed out during a show.
pub const LOCKED_LIVE: &str = "The show is live: bindings are locked until you leave show mode.";
/// Why Reset is greyed out during a show, for a value that is not live-controllable.
pub const RESET_LOCKED: &str = "The show is live: only Master, Music level and the room's \
     levels change during a show.";

/// The values a fader may move during a show, as `param_slider` lets them.
const LIVE_IN_SHOW: [&str; 4] = [
    "/show/master",
    "/music/volume",
    "/ambient/level",
    "/ambient/sound_level",
];

/// The Reset item: "Reset to default (100%)".
#[must_use]
pub fn reset_label(shown: &str) -> String {
    format!("Reset to default ({shown})")
}

/// The item that forgets the MIDI controls tied to the parameter.
#[must_use]
pub fn clear_midi_label(bound: usize) -> String {
    format!("Clear MIDI binding ({bound} bound)")
}

/// The item that forgets the camera zones and gestures tied to the parameter.
#[must_use]
pub fn clear_camera_label(bound: usize) -> String {
    format!("Clear Camera binding ({bound} bound)")
}

/// What the status line says once the address is copied.
#[must_use]
pub fn copied_status(address: &str) -> String {
    format!("Copied OSC address {address}")
}

/// A number the way a plain slider shows it: two decimals.
#[must_use]
pub fn plain(v: f64) -> String {
    format!("{v:.2}")
}

/// A value for a menu item: numbers through `fmt`, switches as On or Off.
#[must_use]
pub fn shown(value: &ParamValue, fmt: fn(f64) -> String) -> String {
    match value {
        ParamValue::Bool(on) => if *on { "On" } else { "Off" }.to_string(),
        ParamValue::Text(t) => t.clone(),
        ParamValue::Number(n) => fmt(*n),
    }
}

/// What `address` is when nothing has changed it, in `project` (a projector's colour and
/// blend, a surface's look, a source's speed and a room effect's tuning; the show-wide values
/// come from a fresh project). `None` for a parameter with no single default (a corner, a
/// crop, a colour that was picked).
#[must_use]
pub fn param_default(project: &Project, address: &str) -> Option<ParamValue> {
    let addr = ParamAddress::parse(address).ok()?;
    let segs: Vec<&str> = addr.segments().iter().map(String::as_str).collect();
    match segs.as_slice() {
        ["ambient", "piece", id, rest @ ..] => {
            let piece = project.ambient.pieces.iter().find(|p| p.id == *id)?;
            match rest {
                ["opacity"] => Some(ParamValue::Number(1.0)),
                ["visible"] => Some(ParamValue::Bool(true)),
                ["backdrop"] => Some(ParamValue::Bool(false)),
                ["layer", lid, "opacity"] => piece
                    .layers
                    .iter()
                    .any(|l| l.id == *lid)
                    .then_some(ParamValue::Number(1.0)),
                _ => None,
            }
        }
        ["show" | "music" | "ambient" | "game" | "lightbar", ..] => {
            Project::default().get_param(&addr)
        }
        ["output", id, ..] => {
            let mut output = project.output(id)?.clone();
            output.enabled = true;
            output.color = ColorAdjust::default();
            output.blend = EdgeBlend::none();
            let fresh = Project {
                outputs: vec![output],
                ..Project::default()
            };
            fresh.get_param(&addr)
        }
        ["surface", id, "opacity" | "level"] => {
            project.surface(id).map(|_| ParamValue::Number(1.0))
        }
        ["surface", id, "focus", "x"] => project.surface(id).map(|_| ParamValue::Number(FOCUS.x)),
        ["surface", id, "focus", "y"] => project.surface(id).map(|_| ParamValue::Number(FOCUS.y)),
        // What the surface would get if its content were put on it now.
        ["surface", id, "fit"] => {
            let kind = &project.source(&project.surface(id)?.source)?.kind;
            Some(ParamValue::Number(Fit::for_content(kind).number()))
        }
        ["surface", id, "visible"] => project.surface(id).map(|_| ParamValue::Bool(true)),
        ["source", id, rest @ ..] => {
            if let Some(light) = lumap_core::lamps::light_of(project, id) {
                let fresh = lumap_core::lamps::LightSettings::new(light.shape);
                if let Some(value) = fresh.param(rest) {
                    return Some(value);
                }
            }
            let kind = &project.source(id)?.kind;
            source_default(kind, rest).or_else(|| fresh_number(kind, &addr))
        }
        _ => None,
    }
}

/// The kind a new source of `kind`'s sort starts as: the built-in configs' own defaults, and
/// for the rest every field at its file default (`None` for a kind with fields a file must
/// give).
fn fresh_kind(kind: &SourceKind) -> Option<SourceKind> {
    match kind {
        SourceKind::Pet(p) => Some(SourceKind::Pet(
            p.look
                .as_ref()
                .map_or_else(lumap_core::pet::PetConfig::default, |look| {
                    lumap_core::pet::PetConfig::of_kind(look.kind)
                }),
        )),
        SourceKind::Illusion(_) => Some(SourceKind::Illusion(
            lumap_core::illusion::IllusionConfig::default(),
        )),
        // A fresh widget of the same kind, its kind's own words and first look.
        SourceKind::Widget(w) => Some(SourceKind::Widget(
            lumap_core::project::WidgetConfig::preset(w.kind),
        )),
        SourceKind::DeviceStatus(_) => Some(SourceKind::DeviceStatus(
            lumap_core::project::DeviceStatus::default(),
        )),
        SourceKind::NowPlaying(_) => Some(SourceKind::NowPlaying(
            lumap_core::project::NowPlaying::default(),
        )),
        _ => {
            let value = serde_json::to_value(kind).ok()?;
            let tag = value.get("kind")?.clone();
            serde_json::from_value(serde_json::json!({ "kind": tag })).ok()
        }
    }
}

/// A source's number at `addr` as a fresh source of its kind has it (a banner's speed, a
/// pet's scale, a widget's minutes). Numbers only: a fresh source's words or switches are not
/// something to go back to.
fn fresh_number(kind: &SourceKind, addr: &ParamAddress) -> Option<ParamValue> {
    let source = lumap_core::project::Source {
        id: addr.segments().get(1)?.clone(),
        kind: fresh_kind(kind)?,
    };
    let fresh = Project {
        sources: vec![source],
        ..Project::default()
    };
    fresh
        .get_param(addr)
        .filter(|v| matches!(v, ParamValue::Number(_)))
}

fn source_default(kind: &SourceKind, rest: &[&str]) -> Option<ParamValue> {
    match (rest, kind) {
        (
            ["speed"],
            SourceKind::Generator { .. } | SourceKind::Room { .. } | SourceKind::RoomEdges { .. },
        ) => Some(ParamValue::Number(1.0)),
        (["speed"], k) if k.playback().is_some() => Some(ParamValue::Number(1.0)),
        (["audio_reactive"], SourceKind::Generator { .. }) => Some(ParamValue::Bool(false)),
        (["beats_per_cycle"], SourceKind::Generator { .. }) => Some(ParamValue::Number(0.0)),
        (["dial"], SourceKind::Generator { pattern, .. }) => pattern
            .dial()
            .map(|d| ParamValue::Number(f64::from(d.default))),
        ([name], SourceKind::Room { effect, .. }) => effect.start_tuning().param(name),
        _ => None,
    }
}

/// Whether two values are the same, numbers to within a hair.
fn same(a: &ParamValue, b: &ParamValue) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => (x - y).abs() < 1e-9,
        _ => a == b,
    }
}

/// Sets `address` the way its control would: one undo step in the editor, live during a show
/// for the values a show may change. False when nothing could change it.
fn set_now(editor: &mut Editor, address: &str, value: ParamValue) -> bool {
    if editor.show_mode {
        if !LIVE_IN_SHOW.contains(&address) {
            return false;
        }
        let Ok(addr) = ParamAddress::parse(address) else {
            return false;
        };
        let now = editor.sources.time();
        return editor.handle_control(
            &ParamPatch {
                address: addr,
                value,
            },
            now,
        );
    }
    let done = editor.set_param(address, value);
    editor.commit();
    done
}

/// Whether `r` changed by the left button or the keyboard. egui moves a slider to the pointer
/// under any button, so a right-click that opens the menu would set the value too: a change
/// while the right button is down or coming up is not the user's.
#[must_use]
pub fn moved(r: &egui::Response) -> bool {
    r.changed()
        && !r.ctx.input(|i| {
            i.pointer.button_down(egui::PointerButton::Secondary)
                || i.pointer.button_released(egui::PointerButton::Secondary)
        })
}

/// Puts `value` back to `was` when `r` changed only because the right button opened the menu
/// (see [`moved`]), for a control whose edit is found by comparing values afterwards.
pub fn hold<T>(r: &egui::Response, value: &mut T, was: T) {
    if r.changed() && !moved(r) {
        *value = was;
    }
}

/// Attaches the shared parameter menu to `r`, the response of a slider or a toggle bound to
/// `address`. `range` is the slider's (so MIDI learn spans what the slider spans; `None` for a
/// toggle) and `fmt` shows a number the way the slider does.
pub(in crate::editor::panels) fn param_menu(
    r: &egui::Response,
    editor: &mut Editor,
    address: &str,
    range: Option<(f64, f64)>,
    fmt: fn(f64) -> String,
) {
    // A slider's rail senses drags only, so egui never sees a secondary *click* on it and
    // `Response::context_menu` alone would open over the number box but not the rail.
    let over = r.contains_pointer()
        && r.ctx
            .input(|i| i.pointer.button_clicked(egui::PointerButton::Secondary));
    let mut popup = egui::Popup::context_menu(r);
    if over {
        popup = popup.open_memory(Some(egui::SetOpenCommand::Bool(true)));
    }
    popup.show(|ui| param_items(ui, editor, address, range, fmt));
}

fn param_items(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    address: &str,
    range: Option<(f64, f64)>,
    fmt: fn(f64) -> String,
) {
    ui.label(
        egui::RichText::new(format!("Parameter {address}"))
            .weak()
            .small(),
    );
    reset_item(ui, editor, address, fmt);
    if address == "/show/master"
        && ui
            .button(MASTER_TO_BLACK)
            .on_hover_text("Master to nothing at once; Reset brings it back to 100%")
            .clicked()
    {
        editor.cancel_master_fade();
        set_now(editor, address, ParamValue::Number(0.0));
        ui.close();
    }
    if address == "/show/master" {
        master_fade_items(ui, editor);
    }
    ui.separator();
    let switch = editor
        .get_param(address)
        .is_some_and(|v| matches!(v, ParamValue::Bool(_)));
    let mode = if switch {
        MidiMode::Switch
    } else {
        MidiMode::Fader
    };
    midi_items(ui, editor, address, range, mode);
    camera_items(ui, editor, address, mode);
    ui.separator();
    if ui
        .button(COPY_OSC)
        .on_hover_text("Copy this parameter's OSC address, to send it from another app")
        .clicked()
    {
        ui.ctx().copy_text(address.to_string());
        editor.status = copied_status(address);
        ui.close();
    }
    if let Some((topic_label, target)) = super::dialogs::help_topics::param_topic(address) {
        ui.separator();
        if super::dialogs::help_topics::help_link_button(
            ui,
            HELP_FOR_THIS,
            topic_label,
            target,
            editor.show_mode,
            !editor.open_outputs.is_empty(),
        )
        .clicked()
        {
            ui.close();
        }
    }
}

fn reset_item(ui: &mut egui::Ui, editor: &mut Editor, address: &str, fmt: fn(f64) -> String) {
    let default = param_default(&editor.project, address);
    let current = editor.get_param(address);
    let label = default.as_ref().map_or_else(
        || "Reset to default".to_string(),
        |d| reset_label(&shown(d, fmt)),
    );
    let locked = editor.show_mode && !LIVE_IN_SHOW.contains(&address);
    let at_default = matches!((&default, &current), (Some(d), Some(c)) if same(d, c));
    let why = if default.is_none() {
        NO_DEFAULT
    } else if locked {
        RESET_LOCKED
    } else {
        AT_DEFAULT
    };
    if ui
        .add_enabled(
            default.is_some() && !locked && !at_default,
            egui::Button::new(label),
        )
        .on_hover_text("Back to the value a new show starts with, as one undo step")
        .on_disabled_hover_text(why)
        .clicked()
    {
        if let Some(d) = default {
            set_now(editor, address, d);
        }
        ui.close();
    }
}

fn midi_items(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    address: &str,
    range: Option<(f64, f64)>,
    mode: MidiMode,
) {
    let live = editor.show_mode;
    let armed = editor
        .midi_learn
        .as_ref()
        .is_some_and(|(a, _)| a == address);
    let learn = if armed { STOP_MIDI_LEARN } else { MIDI_LEARN };
    let learn_btn = super::with_term_extra(
        ui.add_enabled(!live, egui::Button::new(learn))
            .on_disabled_hover_text(LOCKED_LIVE),
        "MIDI learn",
        "Then move a MIDI control: it drives this parameter.",
    );
    if learn_btn.clicked() {
        if armed {
            editor.cancel_midi_learn();
        } else {
            let safe_mode = if mode == MidiMode::Fader && lumap_core::camlearn::is_blackout(address)
            {
                MidiMode::Switch
            } else {
                mode
            };
            if let Some((min, max)) = range {
                editor.arm_midi_learn_ranged(address, safe_mode, min, max);
            } else {
                editor.arm_midi_learn(address, safe_mode);
            }
        }
        ui.close();
    }
    let bound = editor
        .project
        .midi
        .mappings
        .iter()
        .filter(|m| m.address == address)
        .count();
    if bound > 0
        && ui
            .add_enabled(!live, egui::Button::new(clear_midi_label(bound)))
            .on_hover_text(
                "Forget every MIDI control tied to this parameter (undo brings them back)",
            )
            .on_disabled_hover_text(LOCKED_LIVE)
            .clicked()
    {
        let a = address.to_string();
        editor.edit_named("Clear MIDI binding", move |p| p.midi.forget(&a));
        editor.status = format!(
            "{} is no longer on a MIDI control. Undo brings it back.",
            plain_words::address(address)
        );
        ui.close();
    }
}

fn camera_items(ui: &mut egui::Ui, editor: &mut Editor, address: &str, mode: MidiMode) {
    let live = editor.show_mode;
    let armed = editor
        .cam_learn
        .as_ref()
        .is_some_and(|l| l.address == address);
    let learn = if armed {
        STOP_CAMERA_LEARN
    } else {
        CAMERA_LEARN
    };
    let learn_btn = super::with_term_extra(
        ui.add_enabled(!live, egui::Button::new(learn))
            .on_disabled_hover_text(LOCKED_LIVE),
        "Camera learn",
        "Teach it on the Camera card, in Perform, Control: do it three times, then say yes.",
    );
    if learn_btn.clicked() {
        if armed {
            editor.cam_learn = None;
        } else {
            let safe_mode = if mode == MidiMode::Fader && lumap_core::camlearn::is_blackout(address)
            {
                MidiMode::Switch
            } else {
                mode
            };
            super::steps::camera_learn::start(editor, address, safe_mode);
        }
        ui.close();
    }
    let bound = editor
        .project
        .camera
        .map
        .mappings
        .iter()
        .filter(|m| m.address == address)
        .count();
    if bound > 0
        && ui
            .add_enabled(!live, egui::Button::new(clear_camera_label(bound)))
            .on_hover_text(
                "Forget every zone and gesture tied to this parameter (undo brings them back)",
            )
            .on_disabled_hover_text(LOCKED_LIVE)
            .clicked()
    {
        let a = address.to_string();
        editor.edit_named("Clear Camera binding", move |p| p.camera.map.forget(&a));
        editor.status = format!(
            "{} is no longer tied to the camera. Undo brings it back.",
            plain_words::address(address)
        );
        ui.close();
    }
}

/// The top bar's Blackout button: the same toggle, Hold Wall, and Master to black.
pub(in crate::editor::panels) fn blackout_menu(r: &egui::Response, editor: &mut Editor) {
    r.context_menu(|ui| {
        if ui
            .button(TOGGLE_BLACKOUT)
            .on_hover_text("Every projector black, or back as it was")
            .clicked()
        {
            let now = editor.sources.time();
            editor.toggle_blackout(now);
            ui.close();
        }
        let held = editor.stage.wall_held;
        let hold_btn = super::with_term_description(ui.button(hold_label(held)), hold_label(held));
        if hold_btn.clicked() {
            editor.set_wall_held(!held);
            ui.close();
        }
        if ui
            .button(MASTER_TO_BLACK)
            .on_hover_text("Master to nothing at once; Blackout stays as it is")
            .clicked()
        {
            editor.cancel_master_fade();
            set_now(editor, "/show/master", ParamValue::Number(0.0));
            ui.close();
        }
        master_fade_items(ui, editor);
    });
}

/// "Fade master to black" and "Fade master back": a timed Master ramp on the show clock, live
/// in show mode, stopped by a hand on the fader.
fn master_fade_items(ui: &mut egui::Ui, editor: &mut Editor) {
    let master = editor
        .get_param("/show/master")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0);
    let secs = lumap_session::state::master_fade::MASTER_FADE_SECONDS;
    if ui
        .add_enabled(master > 1e-9, egui::Button::new(FADE_TO_BLACK))
        .on_hover_text(format!(
            "Master down to 0% over {secs:.0} seconds; move the fader to stop it"
        ))
        .on_disabled_hover_text(BLACK_ALREADY)
        .clicked()
    {
        let now = editor.sources.time();
        editor.fade_master_to_black(now);
        ui.close();
    }
    let back = editor.master_fade.restore.unwrap_or(1.0);
    if ui
        .add_enabled((back - master).abs() > 1e-9, egui::Button::new(FADE_BACK))
        .on_hover_text(format!(
            "Master back up over {secs:.0} seconds to where it was before it faded to black"
        ))
        .on_disabled_hover_text(BACK_ALREADY)
        .clicked()
    {
        let now = editor.sources.time();
        editor.fade_master_back(now);
        ui.close();
    }
}

/// Unified Hold the wall / Let it follow again wording across menus and bars.
#[must_use]
pub fn hold_label(held: bool) -> &'static str {
    if held {
        "Let it follow again"
    } else {
        "Hold the wall"
    }
}

/// The output pill's right-click: open the placed windows, identify, the Stage view.
pub(in crate::editor::panels) fn output_pill_menu(
    r: &egui::Response,
    editor: &mut Editor,
    actions: &mut Actions,
) {
    r.context_menu(|ui| {
        if ui
            .button(OPEN_PLACED)
            .on_hover_text("Open every projector window that has a display to go on")
            .clicked()
        {
            actions.open_placed_outputs = true;
            ui.close();
        }
        if ui
            .button(IDENTIFY_ALL)
            .on_hover_text("Flash each projector's name on its wall (I)")
            .clicked()
        {
            editor.identify(Instant::now());
            ui.close();
        }
        if ui
            .button(STAGE_LAYOUT)
            .on_hover_text("Where every projector sits on the displays")
            .clicked()
        {
            actions.open_stage_view = true;
            ui.close();
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, RoomTuning};

    fn num(v: Option<ParamValue>) -> f64 {
        v.and_then(|v| v.as_f64()).unwrap()
    }

    #[test]
    fn show_wide_values_default_to_a_fresh_show() {
        let p = demo_project();
        assert!((num(param_default(&p, "/show/master")) - 1.0).abs() < 1e-9);
        assert!((num(param_default(&p, "/music/volume")) - 1.0).abs() < 1e-9);
        assert_eq!(
            param_default(&p, "/show/blackout"),
            Some(ParamValue::Bool(false))
        );
        assert_eq!(param_default(&p, "not an address"), None);
        assert_eq!(param_default(&p, "/nowhere/at/all"), None);
    }

    #[test]
    fn a_projectors_colour_and_blend_default_to_neutral() {
        let mut p = demo_project();
        let id = p.outputs[0].id.clone();
        p.outputs[0].color.brightness = 1.7;
        p.outputs[0].color.gain = [0.5, 0.6, 0.7];
        p.outputs[0].blend.left.width = 0.3;
        p.outputs[0].blend.gamma = 1.4;
        p.outputs[0].enabled = false;
        let d = |key: &str| param_default(&p, &format!("/output/{id}/{key}"));
        assert!((num(d("brightness")) - 1.0).abs() < 1e-9);
        assert!((num(d("gain/g")) - 1.0).abs() < 1e-9);
        assert!(num(d("sharpen")).abs() < 1e-9);
        assert!(num(d("blend/left/width")).abs() < 1e-9);
        assert!((num(d("blend/gamma")) - 2.2).abs() < 1e-9);
        assert_eq!(d("enabled"), Some(ParamValue::Bool(true)));
        assert_eq!(param_default(&p, "/output/nobody/brightness"), None);
    }

    #[test]
    fn a_surface_defaults_to_solid_full_and_shown_and_its_corners_have_none() {
        let p = demo_project();
        let id = p.surfaces[0].id.clone();
        let d = |key: &str| param_default(&p, &format!("/surface/{id}/{key}"));
        assert!((num(d("opacity")) - 1.0).abs() < 1e-9);
        assert!((num(d("level")) - 1.0).abs() < 1e-9);
        assert_eq!(d("visible"), Some(ParamValue::Bool(true)));
        assert_eq!(d("corner/0/x"), None);
        assert_eq!(param_default(&p, "/surface/nobody/opacity"), None);
    }

    #[test]
    fn a_sources_speed_defaults_to_one_and_a_room_effect_to_its_tuning() {
        let mut p = demo_project();
        p.sources.push(lumap_core::project::Source {
            id: "gen".into(),
            kind: SourceKind::Generator {
                pattern: lumap_core::project::GeneratorKind::ALL[0],
                speed: 3.0,
                color: [0.2, 0.3, 0.4, 1.0],
                audio_reactive: true,
                beats_per_cycle: None,
                dial: None,
                restart_token: 0,
                own: lumap_core::project::LookTuning::default(),
            },
        });
        assert!((num(param_default(&p, "/source/gen/speed")) - 1.0).abs() < 1e-9);
        assert_eq!(
            param_default(&p, "/source/gen/audio_reactive"),
            Some(ParamValue::Bool(false))
        );
        assert_eq!(param_default(&p, "/source/gen/color/r"), None);
        // A test pattern has no speed at all.
        assert_eq!(param_default(&p, "/source/grid/speed"), None);
        let room = SourceKind::Room {
            projector: "left".into(),
            effect: lumap_core::project::RoomEffect::Topography,
            speed: 2.0,
            color: [1.0; 4],
            text: String::new(),
            tuning: RoomTuning::default(),
        };
        let tuning = RoomTuning::default();
        assert_eq!(
            source_default(&room, &["intensity"]),
            tuning.param("intensity")
        );
        assert_eq!(
            source_default(&room, &["respect_clutter"]),
            Some(ParamValue::Bool(true))
        );
        assert_eq!(
            source_default(&room, &["speed"]),
            Some(ParamValue::Number(1.0))
        );
        assert_eq!(param_default(&p, "/source/nobody/speed"), None);
    }

    #[test]
    fn an_ambient_piece_defaults_to_full_shown_and_not_a_backdrop() {
        let mut p = demo_project();
        let mut piece = lumap_core::project::Piece::new("glow", "wall-left", "grid");
        piece.opacity = 0.3;
        piece.visible = false;
        piece.backdrop = true;
        let mut layer = lumap_core::project::PieceLayer::new("layer-1", "grid");
        layer.opacity = 0.2;
        piece.layers.push(layer);
        p.ambient.pieces.push(piece);
        let d = |key: &str| param_default(&p, &format!("/ambient/piece/glow/{key}"));
        assert!((num(d("opacity")) - 1.0).abs() < 1e-9);
        assert_eq!(d("visible"), Some(ParamValue::Bool(true)));
        assert_eq!(d("backdrop"), Some(ParamValue::Bool(false)));
        assert!((num(d("layer/layer-1/opacity")) - 1.0).abs() < 1e-9);
        assert_eq!(d("layer/nobody/opacity"), None);
        assert_eq!(d("blend"), None);
        assert_eq!(param_default(&p, "/ambient/piece/nobody/opacity"), None);
        // The scene's own level still comes from a fresh show.
        assert!((num(param_default(&p, "/ambient/level")) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_banner_a_pet_a_widget_and_the_panels_default_to_a_fresh_source_of_their_kind() {
        use lumap_core::project::{BannerLook, PictureFrame, Source, WidgetConfig};
        let mut p = demo_project();
        let mut add = |id: &str, kind: SourceKind| {
            p.sources.push(Source {
                id: id.into(),
                kind,
            });
        };
        add(
            "banner",
            SourceKind::Notifications {
                speed: 7.0,
                color: [0.1; 4],
                passes: 5,
                wide: 9.0,
                images: false,
                image_peak: 0.1,
                picture: PictureFrame::default(),
                banner: BannerLook::default(),
            },
        );
        let pet = lumap_core::pet::PetConfig {
            scale: 0.4,
            ..lumap_core::pet::PetConfig::default()
        };
        add("pet", SourceKind::Pet(pet));
        let widget = WidgetConfig {
            minutes: 50,
            ..WidgetConfig::default()
        };
        add("timer", SourceKind::Widget(widget));
        add(
            "status",
            SourceKind::DeviceStatus(lumap_core::project::DeviceStatus::default()),
        );
        add(
            "playing",
            SourceKind::NowPlaying(lumap_core::project::NowPlaying::default()),
        );
        let d = |a: &str| param_default(&p, a).and_then(|v| v.as_f64());
        let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-6);
        assert!(near(d("/source/banner/speed"), 2.5));
        assert!(near(d("/source/banner/passes"), 2.0));
        assert!(near(d("/source/banner/wide"), 4.0));
        assert!(near(
            d("/source/banner/image_peak"),
            f64::from(lumap_core::project::NOTICE_IMAGE_PEAK)
        ));
        // Words and switches of a fresh source are not something to go back to.
        assert_eq!(param_default(&p, "/source/banner/images"), None);
        assert!(near(
            d("/source/pet/scale"),
            lumap_core::pet::PetConfig::default().scale
        ));
        assert!(near(
            d("/source/timer/minutes"),
            f64::from(WidgetConfig::default().minutes)
        ));
        assert_eq!(param_default(&p, "/source/timer/title"), None);
        assert!(near(
            d("/source/status/peak"),
            f64::from(lumap_core::project::STATUS_PEAK)
        ));
        assert!(near(
            d("/source/playing/peak"),
            f64::from(lumap_core::project::NOW_PLAYING_PEAK)
        ));
    }

    #[test]
    fn values_are_shown_the_way_their_control_shows_them() {
        assert_eq!(shown(&ParamValue::Number(1.0), plain), "1.00");
        assert_eq!(shown(&ParamValue::Bool(true), plain), "On");
        assert_eq!(shown(&ParamValue::Bool(false), plain), "Off");
        assert_eq!(shown(&ParamValue::Text("x".into()), plain), "x");
        assert_eq!(reset_label("100%"), "Reset to default (100%)");
        assert_eq!(clear_midi_label(2), "Clear MIDI binding (2 bound)");
        assert_eq!(clear_camera_label(1), "Clear Camera binding (1 bound)");
        assert_eq!(
            copied_status("/show/master"),
            "Copied OSC address /show/master"
        );
        assert!(same(
            &ParamValue::Number(0.6),
            &ParamValue::Number(0.0 + 0.6)
        ));
        assert!(!same(&ParamValue::Number(0.5), &ParamValue::Number(0.6)));
        assert!(same(&ParamValue::Bool(true), &ParamValue::Bool(true)));
    }

    #[test]
    fn menu_items_are_named_apart_from_the_buttons_beside_them() {
        for (mine, theirs) in [
            (MIDI_LEARN, "MIDI"),
            (STOP_CAMERA_LEARN, "Cancel camera learn"),
            (hold_label(false), "Hold Wall"),
            (hold_label(true), "Resume Live"),
            (TOGGLE_BLACKOUT, "Blackout"),
            (STAGE_LAYOUT, "Open Stage view"),
            (IDENTIFY_ALL, "Identify"),
        ] {
            assert_ne!(mine, theirs);
        }
        for label in [
            MIDI_LEARN,
            STOP_MIDI_LEARN,
            CAMERA_LEARN,
            STOP_CAMERA_LEARN,
            COPY_OSC,
            HELP_FOR_THIS,
            MASTER_TO_BLACK,
            FADE_TO_BLACK,
            FADE_BACK,
            TOGGLE_BLACKOUT,
            OPEN_PLACED,
            IDENTIFY_ALL,
            STAGE_LAYOUT,
        ] {
            assert!(label.is_ascii(), "{label}");
        }
    }
}
