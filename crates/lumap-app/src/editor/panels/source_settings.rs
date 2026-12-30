//! Shared inline transport bar and source parameter controls for both Surface Content tab
//! and Source Inspector.

use super::super::{camera::CameraHub, Editor};
use super::param_menu::{colour_menu, param_menu, plain};
use super::{apply_source_drag, draft_field, finish_drag, midi_learn_button, Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::looks;
use lumap_core::midimap::MidiMode;
use lumap_core::project::{GeneratorKind, SourceKind, TestPattern};

/// Why the Open Settings button sits beside a video that cannot play.
pub const NO_FFMPEG: &str = "ffmpeg was not found, so this video cannot play.";

/// The button that opens Settings where ffmpeg is set.
pub const OPEN_SETTINGS: &str = "Open Settings";

/// The file's own name, the last part of `path`, for showing; the full path goes in a tooltip.
#[must_use]
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or(path)
}

/// The file's name, with the full path when the pointer rests on it, and Relink.
fn file_row(ui: &mut egui::Ui, id: &str, path: &str, actions: &mut Actions) {
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("File: {}", file_name(path)))
            .on_hover_text(path);
        if ui
            .small_button("Relink file…")
            .on_hover_text("Point this source at the file again, if it moved")
            .clicked()
        {
            actions.relink_source = Some(id.to_string());
        }
    });
}

/// Play/Pause, Restart, Loop, Position scrub, Speed slider, and MIDI learn for Video & Sequence.
/// The MIDI chip and the raw OSC addresses show in Studio mode only (`studio`); in Starter the
/// addresses are in the Speed slider's tooltip.
fn source_transport(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    kind: &SourceKind,
    studio: bool,
) {
    let Some(pb) = kind.playback() else {
        return;
    };
    ui.separator();
    ui.horizontal(|ui| {
        if ui
            .button(if pb.paused { "Play" } else { "Pause" })
            .clicked()
        {
            editor.edit_source(id, |k| {
                if let Some(p) = k.playback_mut() {
                    p.paused = !p.paused;
                }
            });
        }
        if ui.button("Restart").clicked() {
            editor.edit_source(id, |k| {
                if let Some(p) = k.playback_mut() {
                    p.restart_token = p.restart_token.wrapping_add(1);
                }
            });
            editor.sync_live_sources();
        }
        let mut looping = pb.looping;
        if ui.checkbox(&mut looping, "Loop").changed() {
            editor.edit_source(id, |k| {
                if let Some(p) = k.playback_mut() {
                    p.looping = looping;
                }
            });
        }
    });
    if let Some((mut at, Some(length))) = editor.sources.playhead(id) {
        if length > 0.0 {
            let r = ui.add(
                egui::Slider::new(&mut at, 0.0..=length)
                    .text("Position")
                    .custom_formatter(|v, _| clock(v)),
            );
            if r.changed() {
                editor.sources.seek(id, at);
            }
        }
    }
    let mut speed = pb.speed;
    let addresses = format!("OSC: /source/{id}/play|loop|speed|restart");
    ui.horizontal(|ui| {
        let r = ui
            .add(egui::Slider::new(&mut speed, 0.0..=4.0).text("Speed"))
            .on_hover_text(&addresses);
        let speed_address = format!("/source/{id}/speed");
        param_menu(&r, editor, &speed_address, Some((0.0, 4.0)), plain);
        apply_source_drag(editor, id, &r, |k| {
            if let Some(p) = k.playback_mut() {
                p.speed = speed;
            }
        });
        if studio {
            midi_learn_button(ui, editor, &format!("/source/{id}/speed"), MidiMode::Fader);
        }
    });
    if studio {
        ui.label(RichText::new(addresses).weak().small());
    }
}

/// The transport (for sources that play), then the parameters specific to each
/// [`SourceKind`] variant.
pub(in crate::editor::panels) fn source_settings(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    camera: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
    kind: &SourceKind,
) {
    source_transport(ui, editor, id, kind, state.ui_mode.is_studio());
    match kind {
        SourceKind::Generator {
            pattern,
            speed,
            color,
            audio_reactive,
            beats_per_cycle,
            dial,
            ..
        } => {
            generator_controls(
                ui,
                editor,
                id,
                (*pattern, *speed, *color, *audio_reactive),
                state.ui_mode.is_studio(),
            );
            beat_toggle(ui, editor, id, *pattern, *beats_per_cycle);
            look_dial(ui, editor, id, *pattern, *dial);
            super::steps::sing_ui::section(ui, editor, id, kind);
            start_again(ui, editor, id, *pattern);
            if !lumap_session::room_ear::listens(kind) {
                super::steps::room::moment::button(ui, editor, id);
            }
            reset_look(ui, editor, id, kind);
        }
        SourceKind::Sequence { fps, path, .. } => {
            sequence_controls(ui, editor, id, actions, *fps, path);
        }
        SourceKind::Video { path, .. } | SourceKind::Image { path } => {
            ui.separator();
            file_row(ui, id, path, actions);
            if matches!(kind, SourceKind::Video { .. }) && !state.ffmpeg_ok {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(crate::theme::LIVE, NO_FFMPEG);
                    if ui
                        .small_button(OPEN_SETTINGS)
                        .on_hover_text("Settings > Video: find ffmpeg, or point lumap at it")
                        .clicked()
                    {
                        state.settings_open = true;
                    }
                });
            }
        }
        // Its colour is a stand-in: what it shows is set in its own card.
        SourceKind::Solid { .. } if lumap_core::stand_in::is_app_drawn(&editor.project, id) => {}
        SourceKind::Solid { color } => solid_controls(ui, editor, id, *color),
        SourceKind::TestPattern { pattern } => test_pattern_controls(ui, editor, id, *pattern),
        SourceKind::Spout { sender } => spout_controls(ui, editor, id, state, sender),
        SourceKind::Camera { .. } | SourceKind::Room { .. } | SourceKind::Paint { .. } => {
            super::steps::room::controls(ui, editor, id, kind, camera, state, actions);
        }
        SourceKind::Clock { .. } => {
            super::steps::ambient::clock_controls(ui, editor, id, kind, state);
        }
        SourceKind::NoticeGlow { .. } => {
            super::steps::ambient::notice_glow_controls(ui, editor, id, kind);
        }
        SourceKind::Notifications { .. } => {
            super::steps::ambient::notice_controls(ui, editor, id, kind);
        }
        SourceKind::DeviceStatus(_) => {
            super::steps::status::controls(ui, editor, id, kind);
        }
        SourceKind::NowPlaying(_) => {
            super::steps::now_playing::controls(ui, editor, id, kind);
        }
        SourceKind::RoomView { .. } | SourceKind::RoomEdges { .. } => {
            super::steps::roomview::controls(ui, editor, id, kind);
        }
        SourceKind::Pet(_) | SourceKind::Illusion(_) => {
            super::steps::ambient_inspectors::pet_or_illusion_controls(ui, editor, id, kind);
        }
        SourceKind::Widget(_) => {
            super::steps::ambient_widget_inspector::widget_controls(
                ui, editor, id, kind, state, actions,
            );
        }
        SourceKind::Screen(share) => {
            super::steps::screens_picker::screen_controls(ui, editor, id, share, state);
        }
        SourceKind::Turns(turns) => super::steps::turns::controls(ui, editor, id, turns),
        SourceKind::BringToLife(cfg) => {
            super::steps::bring_to_life_ui::controls(ui, editor, id, cfg);
        }
    }
}

fn generator_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    (pattern, speed, color, reactive): (GeneratorKind, f32, [f32; 4], bool),
    studio: bool,
) {
    ui.separator();
    let mut chosen = pattern;
    egui::ComboBox::from_label("Pattern")
        .selected_text(chosen.label())
        .show_ui(ui, |ui| {
            for g in GeneratorKind::ALL {
                ui.selectable_value(&mut chosen, g, g.label());
            }
        });
    if chosen != pattern {
        editor.edit_source(id, |k| *k = looks::with_pattern(k, chosen));
    }
    let mut sp = speed;
    ui.horizontal(|ui| {
        let r = ui
            .add(egui::Slider::new(&mut sp, 0.0..=4.0).text("Animation speed"))
            .on_hover_text(format!("OSC: /source/{id}/speed"));
        param_menu(
            &r,
            editor,
            &format!("/source/{id}/speed"),
            Some((0.0, 4.0)),
            plain,
        );
        apply_source_drag(editor, id, &r, |k| {
            if let SourceKind::Generator { speed, .. } = k {
                *speed = sp;
            }
        });
        if studio {
            midi_learn_button(ui, editor, &format!("/source/{id}/speed"), MidiMode::Fader);
        }
    });
    if let Some(warning) = chosen.photosensitivity_warning(sp) {
        ui.colored_label(crate::theme::LIVE, warning);
    }
    let mut c = color;
    ui.horizontal(|ui| {
        let label = ui.label("Tint");
        let cr = ui
            .color_edit_button_rgba_unmultiplied(&mut c)
            .labelled_by(label.id);
        if cr.changed()
            && c.iter()
                .zip(color.iter())
                .any(|(a, b)| (a - b).abs() > f32::EPSILON)
        {
            editor.edit_source_live(id, false, |k| {
                if let SourceKind::Generator { color, .. } = k {
                    *color = c;
                }
            });
        }
        finish_drag(editor, &cr);
        colour_menu(&cr, editor, id);
    });
    music_toggle(ui, editor, id, reactive, studio);
    if chosen == GeneratorKind::FlameOrgan && !reactive {
        ui.label(
            RichText::new("This look needs the music to do anything.")
                .small()
                .color(crate::theme::WARNING),
        );
    }
}

/// The label of the switch that holds a look with a pulse on the song's beats.
pub const KEEP_THE_BEAT: &str = "Keep the song's beat";

/// The switch that holds a look with a pulse on the beats of the song that plays; nothing for
/// a look without one.
fn beat_toggle(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    pattern: GeneratorKind,
    beats: Option<f64>,
) {
    let Some((_, suits)) = pattern.cycle() else {
        return;
    };
    let address = format!("/source/{id}/beats_per_cycle");
    let mut on = beats.is_some();
    let r = ui.checkbox(&mut on, KEEP_THE_BEAT).on_hover_text(format!(
        "One round of the look lasts {:.0} beats of the song that plays, on its own beats. It \
         runs at its speed while no song the show maker listened to is heard. OSC: {address}",
        beats.unwrap_or(suits)
    ));
    if r.changed() {
        editor.edit_source(id, |k| {
            if let SourceKind::Generator {
                beats_per_cycle, ..
            } = k
            {
                *beats_per_cycle = on.then_some(suits);
            }
        });
    }
    param_menu(&r, editor, &address, None, plain);
}

/// A look's one dial, under its own name and over its own measure ("How many stars", 0 to
/// 240), kept as 0 to 1 at `/source/<id>/dial`; nothing for a look without one.
fn look_dial(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    pattern: GeneratorKind,
    dial: Option<f32>,
) {
    let Some(d) = pattern.dial() else {
        return;
    };
    let address = format!("/source/{id}/dial");
    let mut value = d.value(dial);
    let (low, high) = d.range;
    ui.horizontal(|ui| {
        let mut slider = egui::Slider::new(&mut value, low..=high).text(d.label);
        if d.whole {
            slider = slider.integer();
        }
        let r = ui
            .add(slider)
            .on_hover_text(format!("OSC: {address} (0 to 1)"));
        param_menu(&r, editor, &address, Some((0.0, 1.0)), plain);
        apply_source_drag(editor, id, &r, |k| {
            if let SourceKind::Generator { dial, .. } = k {
                *dial = Some(d.at(value));
            }
        });
    });
}

/// The button that runs a look with a beginning from that beginning.
pub const START_AGAIN: &str = "Start again";

/// Start again, for a look with a beginning (`/source/<id>/restart`); nothing for any other.
fn start_again(ui: &mut egui::Ui, editor: &mut Editor, id: &str, pattern: GeneratorKind) {
    if !pattern.has_beginning() {
        return;
    }
    if ui
        .button(START_AGAIN)
        .on_hover_text(format!(
            "Runs the look from its beginning, here and on the wall. OSC: /source/{id}/restart"
        ))
        .clicked()
    {
        editor.edit_source(id, |k| {
            if let SourceKind::Generator { restart_token, .. } = k {
                *restart_token = restart_token.wrapping_add(1);
            }
        });
        editor.sync_live_sources();
    }
}

/// The button that gives a look its own colour, speed and answer to the music again.
pub const RESET_LOOK: &str = "Reset this look";

/// Reset this look: one undo step, for every surface that shows it. Nothing for a generator
/// that draws no look; greyed out, with the reason, while the look is as it comes.
fn reset_look(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    let Some(own) = looks::reset(kind) else {
        return;
    };
    let shown = editor
        .project
        .surfaces
        .iter()
        .filter(|s| s.source == id)
        .count();
    let wherever = if shown > 1 {
        format!(" It changes on all {shown} surfaces that show it.")
    } else {
        String::new()
    };
    if ui
        .add_enabled(own != *kind, egui::Button::new(RESET_LOOK))
        .on_hover_text(format!(
            "Its own colour, speed and answer to the music again.{wherever}"
        ))
        .on_disabled_hover_text("It has its own colour, speed and answer to the music now.")
        .clicked()
        && editor.edit_source(id, |k| *k = own)
    {
        editor.status = "The look is as it comes again. Undo brings your settings back.".into();
    }
}

/// The label of a generator's `audio_reactive` switch.
pub const MOVE_WITH_MUSIC: &str = "Move with the music";

/// A generator's "Move with the music" switch: one undo step, the parameter menu on it, and in
/// Studio a MIDI learn chip beside it.
fn music_toggle(ui: &mut egui::Ui, editor: &mut Editor, id: &str, reactive: bool, studio: bool) {
    let address = format!("/source/{id}/audio_reactive");
    ui.horizontal(|ui| {
        let mut on = reactive;
        let r = ui.checkbox(&mut on, MOVE_WITH_MUSIC).on_hover_text(format!(
            "It swells and quickens with the song that is playing; nothing changes while \
             nothing plays. OSC: {address}"
        ));
        if r.changed() {
            editor.edit_source(id, |k| {
                if let SourceKind::Generator { audio_reactive, .. } = k {
                    *audio_reactive = on;
                }
            });
        }
        param_menu(&r, editor, &address, None, plain);
        if studio {
            midi_learn_button(ui, editor, &address, MidiMode::Switch);
        }
    });
}

fn sequence_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    actions: &mut Actions,
    fps: f64,
    path: &str,
) {
    ui.separator();
    file_row(ui, id, path, actions);
    let is_gif = path.to_ascii_lowercase().ends_with(".gif");
    let mut f = fps;
    let r = ui
        .add_enabled(
            !is_gif,
            egui::Slider::new(&mut f, 1.0..=120.0).text("Frames per second"),
        )
        .on_disabled_hover_text("GIFs use their own frame timing; adjust Speed instead.");
    apply_source_drag(editor, id, &r, |k| {
        if let SourceKind::Sequence { fps, .. } = k {
            *fps = f;
        }
    });
}

fn solid_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, color: [f32; 4]) {
    ui.separator();
    let mut c = color;
    ui.horizontal(|ui| {
        let label = ui.label("Colour");
        let cr = ui
            .color_edit_button_rgba_unmultiplied(&mut c)
            .labelled_by(label.id);
        if cr.changed()
            && c.iter()
                .zip(color.iter())
                .any(|(a, b)| (a - b).abs() > f32::EPSILON)
        {
            editor.edit_source_live(id, false, |k| {
                if let SourceKind::Solid { color } = k {
                    *color = c;
                }
            });
        }
        finish_drag(editor, &cr);
        colour_menu(&cr, editor, id);
    });
    super::steps::lights_ui::card(ui, editor, id);
}

fn test_pattern_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, pattern: TestPattern) {
    ui.separator();
    let mut chosen = pattern;
    let pattern_label = |p: TestPattern| match p {
        TestPattern::Grid => "Grid",
        TestPattern::Bars => "Colour bars",
        TestPattern::Checker => "Checkerboard",
        TestPattern::Ramp => "Grey ramp",
    };
    egui::ComboBox::from_label("Test pattern")
        .selected_text(pattern_label(chosen))
        .show_ui(ui, |ui| {
            for p in [
                TestPattern::Grid,
                TestPattern::Bars,
                TestPattern::Checker,
                TestPattern::Ramp,
            ] {
                ui.selectable_value(&mut chosen, p, pattern_label(p));
            }
        });
    if chosen != pattern {
        editor.edit_source(id, |k| {
            if let SourceKind::TestPattern { pattern } = k {
                *pattern = chosen;
            }
        });
    }
}

fn spout_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    state: &mut PanelState,
    sender: &str,
) {
    ui.separator();
    ui.horizontal(|ui| {
        let label = ui.label("Spout sender");
        let w = (ui.available_width() - 12.0).clamp(80.0, 180.0);
        let (r, done) = draft_field(
            ui,
            &mut state.draft,
            &format!("spout:{id}"),
            sender,
            w,
            "Active sender (leave empty)",
        );
        r.labelled_by(label.id).on_hover_text(
            "Name of the Windows Spout sender to receive, or blank for the active sender.",
        );
        if let Some(next_sender) = done {
            editor.edit_source(id, |k| {
                if let SourceKind::Spout { sender } = k {
                    *sender = next_sender;
                }
            });
        }
    });
}

/// Seconds as minutes, seconds and tenths: `1:09.2`.
fn clock(seconds: f64) -> String {
    let tenths = (seconds.max(0.0) * 10.0).round() as u64;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::file_name;

    #[test]
    fn a_file_is_shown_by_its_own_name() {
        assert_eq!(file_name("C:/shows/clips/intro.mp4"), "intro.mp4");
        assert_eq!(file_name(r"C:\shows\clips\intro.mp4"), "intro.mp4");
        assert_eq!(file_name("/home/rex/frames/"), "frames");
        assert_eq!(file_name("clip.mp4"), "clip.mp4");
    }
}
