//! The Perform console's safety bus: the strip across the top of Perform that stays exactly
//! where it is when the show goes live. GO (with the GO guard), Back, Stop all, the countdown,
//! the running fade, a live show's Blackout, the master and music faders with the VU meter, a live
//! monitor of every projector, and the health of what the show depends on.

use super::super::super::outputs::{paint_scene, waiting_for_monitor};
use super::super::super::{scene_for, Editor, MonitorInfo};
use super::super::{finish_drag, param_slider, Actions, PanelState};
use super::camera_light;
use crate::theme::PillTone;
use eframe::egui::{self, RichText, Sense, Stroke};
use lumap_core::cues::start_times;
use lumap_core::params::ParamValue;
use lumap_core::project::CameraRole;
use lumap_sources::camera_hub::CameraHub;
use std::sync::Arc;
use std::time::Instant;

/// What the bus reads besides the show itself.
pub struct BusCtx<'a> {
    /// The cameras, for the health strip.
    pub hub: &'a CameraHub,
    /// The texture format the monitors paint in.
    pub format: wgpu::TextureFormat,
    /// The displays that are plugged in.
    pub monitors: &'a [MonitorInfo],
}

/// The bus, as a panel across the top of Perform (and of the live console).
pub fn safety_bus(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    ctx: &BusCtx<'_>,
    actions: &mut Actions,
    now: f64,
) {
    // A controller that is open or mapped is watched: pulled out, the strip says so.
    // Plugged in again, it is opened again by itself, in a live show too.
    if editor.midi.is_some() || !editor.project.midi.mappings.is_empty() {
        state.poll_midi_ports(Instant::now());
        super::midi::reconnect(editor, state);
    }
    egui::Panel::top("lumap-safety-bus").show(ui, |ui| {
        if ui.ctx().content_rect().height() < 620.0 {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 1.0);
            ui.spacing_mut().interact_size.y = 22.0;
            ui.spacing_mut().button_padding.y = 2.0;
        }
        ui.horizontal_wrapped(|ui| transport(ui, editor, now));
        ui.horizontal_wrapped(|ui| safety(ui, editor, now));
        let tall = ui.ctx().content_rect().height() >= 620.0;
        ui.horizontal_wrapped(|ui| {
            // A live show has its monitors large, in the middle.
            if tall && !editor.show_mode {
                monitors(ui, editor, ctx.format, ctx.monitors, 56.0);
            }
            health(ui, editor, state, ctx, actions);
        });
        if let Some(line) = activity(editor) {
            let tip = "The last MIDI message and the last change a controller made: \
                       move a fader and see it arrive.";
            let text = RichText::new(line).weak().small();
            ui.add(egui::Label::new(text).truncate()).on_hover_text(tip);
        }
        if tall {
            ui.add_space(8.0);
        }
    });
}

/// GO, Back, Stop all, the countdown, what GO fades to, the running show and the fade.
#[allow(clippy::too_many_lines)]
fn transport(ui: &mut egui::Ui, editor: &mut Editor, now: f64) {
    let (next, next_text) = {
        let cues = &editor.project.cues;
        let next = editor.cues.next_stop(cues);
        let text = match next {
            Some(i) => {
                // A list that runs itself says when it gets there.
                let at = editor
                    .show_running()
                    .then(|| start_times(cues).get(i).copied())
                    .flatten()
                    .map_or_else(String::new, |at| {
                        format!(" at {}", lumap_core::soundtrack::clock(at))
                    });
                format!("Next: {} · {}{at}", i + 1, super::show::title(&cues[i]))
            }
            None if cues.is_empty() => "Store a cue first".to_string(),
            None => "End of the list: GO a cue below to go back".to_string(),
        };
        (next, text)
    };
    let countdown = editor
        .countdown_remaining(now)
        .map(|(rem, _, message)| (rem, message.to_string()));
    let held = editor.go_guard_holds(now);
    let go_label = match &countdown {
        Some((rem, _)) => format!("GO NOW ({:.0} s)", rem.ceil().max(1.0)),
        None => "GO".to_string(),
    };
    // Bright in a live show. Before it "Go live" is the next step, and one button is bright.
    let (words, fill) = if editor.show_mode {
        (crate::theme::INK, crate::theme::SIGNAL)
    } else {
        (crate::theme::TEXT, crate::theme::RAISED)
    };
    let go = egui::Button::new(
        RichText::new(go_label)
            .size(22.0)
            .family(crate::theme::strong_family())
            .color(words),
    )
    .fill(fill)
    .stroke(Stroke::new(1.0, crate::theme::LINE))
    .corner_radius(egui::CornerRadius::same(8))
    .min_size(egui::vec2(120.0, 36.0));
    let can_go = (next.is_some() || countdown.is_some()) && !held;
    if ui
        .add_enabled(can_go, go)
        .on_hover_text("Fade to the next cue (Space)")
        .on_disabled_hover_text(if held {
            "Held by the GO guard: a doubled press does not skip a cue"
        } else {
            "No cue to fade to"
        })
        .clicked()
    {
        editor.cue_go_with_countdown(None, now);
    }
    let can_back = editor.cues.back_stop(&editor.project.cues, now).is_some();
    if ui
        .add_enabled(can_back, egui::Button::new("Back"))
        .on_hover_text("Back to the start of this part of the show, or to the one before when it has just begun")
        .on_disabled_hover_text("There is no cue before this one")
        .clicked()
    {
        editor.cue_back(now);
    }
    let running = editor.transport(now);
    let busy = running.is_some()
        || editor.cues.fade.is_some()
        || countdown.is_some()
        || editor.show_has_the_room();
    let stop_hover = if editor.project.ambient.enabled {
        "Stops the fade, the cues following on, the countdown and the music. The look \
         stays; GO carries on with the next cue. Because the room is given back, an \
         ambient scene that is on may come up over the look."
    } else {
        "Stops the fade, the cues following on, the countdown and the music. The look \
         stays; GO carries on with the next cue."
    };
    if ui
        .add_enabled(busy, egui::Button::new("Stop all"))
        .on_hover_text(stop_hover)
        .on_disabled_hover_text("Nothing is running")
        .clicked()
    {
        editor.cue_stop();
    }
    if let Some((rem, message)) = &countdown {
        crate::theme::pill_tone(
            ui,
            &format!("{message}: {:.0} s", rem.ceil()),
            PillTone::Live,
        );
        if ui.button("Cancel countdown").clicked() {
            editor.cancel_countdown();
        }
    }
    ui.label(
        RichText::new(next_text)
            .family(crate::theme::strong_family())
            .color(crate::theme::TEXT),
    );
    if let Some(t) = &running {
        let rt = RichText::new(super::show::run_line(t))
            .size(16.0)
            .monospace();
        ui.label(rt.color(crate::theme::SIGNAL));
        if let Some(song) = &t.song {
            ui.label(RichText::new(song).weak().small());
        }
        if let Some(next) = t.next_in {
            let rt = RichText::new(format!("next cue in {next:.0} s")).monospace();
            ui.label(rt.weak().small());
        }
        super::scrub::pause_and_scrub(ui, editor, t, now);
    } else if let Some(left) = editor.take_stop_back_remaining(now) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(250));
        if ui
            .button("Take it back")
            .on_hover_text(format!(
                "Resume the cues and song from where they stopped ({:.0} s left)",
                left.ceil().max(1.0)
            ))
            .clicked()
        {
            editor.take_stop_back(now);
        }
        if let Some(t) = editor.stopped_transport() {
            let rt = RichText::new(super::show::run_line(&t))
                .size(16.0)
                .monospace();
            ui.label(rt.color(crate::theme::MUTED));
        }
    } else {
        if let Some(t) = editor.stopped_transport() {
            if ui
                .button("Start again from here")
                .on_hover_text("Resume the cues and song from the stopped position")
                .clicked()
            {
                editor.start_again_from_here(now);
            }
            let rt = RichText::new(super::show::run_line(&t))
                .size(16.0)
                .monospace();
            ui.label(rt.color(crate::theme::MUTED));
            if let Some(song) = &t.song {
                ui.label(RichText::new(song).weak().small());
            }
            stopped_scrub(ui, editor, &t, now);
        }
        if !start_times(&editor.project.cues).is_empty()
            && editor.cues.current.is_some()
            && ui
                .small_button("From the top")
                .on_hover_text("GO the first cue: the show and its music start again")
                .clicked()
        {
            editor.cue_go(0, now);
        }
    }
    if let Some(fade) = &editor.cues.fade {
        ui.add(
            egui::ProgressBar::new(fade.progress(editor.cues.paused.unwrap_or(now)) as f32)
                .desired_width(90.0)
                .desired_height(10.0)
                .fill(crate::theme::SIGNAL)
                .text("fading"),
        );
    } else {
        ui.allocate_space(egui::vec2(90.0, 10.0));
    }
}

/// Scrub bar for a stopped show so the operator can move to another place before pressing
/// *Start again from here*.
fn stopped_scrub(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    stopped: &super::super::super::state::Transport,
    now: f64,
) {
    let Some(total) = stopped.total.filter(|t| t.is_finite() && *t > 0.0) else {
        return;
    };
    let id = egui::Id::unique("lumap-stopped-show-scrub");
    let mut at = ui
        .data(|d| d.get_temp::<f64>(id))
        .unwrap_or(stopped.elapsed)
        .clamp(0.0, total);
    let label = ui.label(RichText::new(super::scrub::SCRUB_LABEL).weak().small());
    let r = ui
        .add(
            egui::Slider::new(&mut at, 0.0..=total)
                .show_value(false)
                .trailing_fill(true),
        )
        .labelled_by(label.id)
        .on_hover_text("Move the stopped show to another place before starting again");
    if r.dragged() {
        ui.data_mut(|d| d.insert_temp(id, at));
    }
    if r.drag_stopped() || (r.changed() && !r.dragged()) {
        ui.data_mut(|d| d.remove::<f64>(id));
        editor.seek_show(at, now);
    }
}

/// Every projector black at once, and back, from one place.
fn blackout_button(ui: &mut egui::Ui, editor: &mut Editor, now: f64) {
    let blackout = if editor.project.blackout {
        ui.add(
            egui::Button::new(
                RichText::new(super::super::shell::END_BLACKOUT)
                    .family(crate::theme::strong_family())
                    .color(crate::theme::INK),
            )
            .fill(crate::theme::LIVE)
            .stroke(Stroke::NONE),
        )
    } else {
        crate::theme::danger_button(ui, "Blackout")
    };
    if blackout
        .on_hover_text("Every projector goes black at once, and comes back as it was (B)")
        .clicked()
    {
        editor.toggle_blackout(now);
    }
}

/// A live show's blackout, the master and music faders, the VU meter and the GO guard.
fn safety(ui: &mut egui::Ui, editor: &mut Editor, now: f64) {
    // Before the show it is in the top bar, which a live show does not have.
    if editor.show_mode {
        blackout_button(ui, editor, now);
    }
    ui.spacing_mut().slider_width = 90.0;
    param_slider(ui, editor, "Master", "/show/master", 0.0..=1.0);
    param_slider(ui, editor, "Music level", "/music/volume", 0.0..=1.0);
    if editor.jukebox.volume_waits() {
        ui.label(RichText::new("from the next song").weak().small())
            .on_hover_text(
                "lumap's own mixer could not open a sound output, so songs play through \
                 ffplay, which cannot change the level of a song that is already playing: the \
                 new level is heard when the next song starts.",
            );
    }
    vu(ui, editor);
    let label = ui
        .label(RichText::new("GO guard").small())
        .on_hover_text("A second GO within this long after one is ignored (0 is off)");
    let mut guard = editor.project.go_guard;
    let r = ui
        .add_enabled(
            !editor.show_mode,
            egui::DragValue::new(&mut guard)
                .range(0.0..=lumap_core::project::MAX_GO_GUARD)
                .speed(0.05)
                .fixed_decimals(1)
                .suffix(" s"),
        )
        .labelled_by(label.id)
        .on_disabled_hover_text("Locked while the show is live");
    let r = crate::editor::panels::with_term_description(r, "GO guard");
    if r.changed() {
        editor.set_param("/show/go_guard", ParamValue::Number(guard));
    }
    finish_drag(editor, &r);
}

/// What the meter has to show: the loudest of what lumap can measure, or nothing to measure.
/// Songs and the room's ambient sound both play through lumap's own mixer, which reports its
/// peaks; songs that fall back to one ffplay each report no level.
pub fn vu_levels(editor: &Editor) -> Option<[f32; 2]> {
    let song = editor
        .jukebox
        .playing()
        .then(|| editor.jukebox.levels())
        .flatten();
    let room = editor.ambient_sound.levels();
    match (song, room) {
        (Some(a), Some(b)) => Some([a[0].max(b[0]), a[1].max(b[1])]),
        (one, other) => one.or(other),
    }
}

/// The meter's accessible name: what it reads, in words.
pub fn vu_label(levels: Option<[f32; 2]>) -> String {
    match levels {
        Some([left, right]) => format!(
            "VU left {:.0} %, right {:.0} %",
            left.clamp(0.0, 1.0) * 100.0,
            right.clamp(0.0, 1.0) * 100.0
        ),
        None => "VU: no meter".to_string(),
    }
}

/// The stereo VU meter: two bars, left over right.
fn vu(ui: &mut egui::Ui, editor: &Editor) {
    let levels = vu_levels(editor);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(96.0, 16.0), Sense::hover());
    let painter = ui.painter();
    for (row, level) in [0.0_f32, 8.0].into_iter().zip(levels.unwrap_or([0.0; 2])) {
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.top() + 1.0 + row),
            egui::vec2(rect.width(), 6.0),
        );
        painter.rect_filled(bar, 2.0, crate::theme::RAISED);
        let level = level.clamp(0.0, 1.0);
        if level > 0.0 {
            let lit = egui::Rect::from_min_size(bar.min, egui::vec2(bar.width() * level, 6.0));
            let colour = if level > 0.9 {
                crate::theme::LIVE
            } else {
                crate::theme::SIGNAL
            };
            painter.rect_filled(lit, 2.0, colour);
        }
    }
    if levels.is_none() {
        let font = egui::TextStyle::Small.resolve(ui.style());
        let align = egui::Align2::CENTER_CENTER;
        painter.text(rect.center(), align, "no meter", font, crate::theme::MUTED);
    }
    let label = vu_label(levels);
    response
        .on_hover_text(if levels.is_some() {
            "Peak level, left over right, of what plays through lumap's own mixer: the \
             show's songs and the room's ambient sound."
        } else {
            "Nothing to meter: no song or ambient sound plays through lumap's mixer (songs \
             that fall back to ffplay report no level)."
        })
        .widget_info(move || egui::WidgetInfo::labeled(egui::Role::Meter, true, label.clone()));
}

/// What an unplugged projector's picture says.
const UNPLUGGED: &str = "Unplugged. The show goes on and returns here when it is back.";

/// Says over a monitor's picture, dimmed, that it is not on the wall.
fn unplugged_words(ui: &egui::Ui, rect: egui::Rect) {
    let (words, size) = if rect.height() < 120.0 {
        ("Unplugged", 11.0)
    } else {
        (UNPLUGGED, 14.0)
    };
    let dim = egui::Color32::from_black_alpha(190);
    ui.painter().rect_filled(rect.shrink(1.0), 3.0, dim);
    let galley = ui.painter().layout(
        words.into(),
        egui::FontId::proportional(size),
        crate::theme::TEXT,
        rect.width() - 12.0,
    );
    let at = rect.center() - galley.size() / 2.0;
    ui.painter().galley(at, galley, crate::theme::TEXT);
}

/// A small live picture of every projector that is on, `height` points high.
pub fn monitors(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    format: wgpu::TextureFormat,
    displays: &[MonitorInfo],
    height: f32,
) {
    let outputs: Vec<(String, f32)> = editor
        .project
        .outputs
        .iter()
        .filter(|o| o.enabled)
        .map(|o| (o.id.clone(), o.width.max(1) as f32 / o.height.max(1) as f32))
        .collect();
    for (id, aspect) in outputs {
        let size = egui::vec2((height * aspect).clamp(height, height * 2.4), height);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect_filled(rect, 3.0, egui::Color32::BLACK);
        if let Some(scene) = scene_for(editor, &id) {
            paint_scene(
                ui,
                rect.shrink(1.0),
                format!("monitor:{id}"),
                Arc::clone(&scene),
                format,
            );
        }
        let open = editor.open_outputs.contains(&id);
        let unplugged = open
            && editor
                .project
                .output(&id)
                .is_some_and(|o| waiting_for_monitor(o, displays));
        let line = if unplugged {
            crate::theme::LIVE
        } else if open {
            crate::theme::SIGNAL
        } else {
            crate::theme::LINE
        };
        ui.painter()
            .rect_stroke(rect, 3.0, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        ui.painter().text(
            rect.left_bottom() + egui::vec2(4.0, -3.0),
            egui::Align2::LEFT_BOTTOM,
            &id,
            egui::FontId::proportional(10.0),
            crate::theme::TEXT,
        );
        if unplugged {
            unplugged_words(ui, rect);
        }
        let label = if unplugged {
            format!("Monitor {id}: unplugged")
        } else {
            format!("Monitor {id}")
        };
        response
            .on_hover_text(if unplugged {
                format!("The display of projector {id} is gone. {UNPLUGGED}")
            } else if open {
                format!("What projector {id} shows now. Its window is open.")
            } else {
                format!("What projector {id} would show. Its window is closed.")
            })
            .widget_info(move || egui::WidgetInfo::labeled(egui::Role::Image, true, label.clone()));
    }
}

/// One pill of the health strip: what it says, how it is doing, and more on hover.
#[derive(Debug, Clone, PartialEq)]
pub struct Health {
    /// The pill's text.
    pub text: String,
    /// How it is doing.
    pub tone: PillTone,
    /// More, on hover.
    pub more: String,
}

impl Health {
    fn new(text: impl Into<String>, tone: PillTone, more: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tone,
            more: more.into(),
        }
    }
}

/// The projectors' pill. `None` when the show has none.
pub fn projector_health(editor: &Editor, displays: &[MonitorInfo]) -> Option<Health> {
    let project = &editor.project;
    project.outputs.iter().find(|o| o.enabled)?;
    let open: Vec<_> = editor
        .open_outputs
        .iter()
        .filter_map(|id| project.output(id))
        .collect();
    let gone: Vec<&str> = open
        .iter()
        .filter(|o| waiting_for_monitor(o, displays))
        .map(|o| o.id.as_str())
        .collect();
    let small = editor.small_windows();
    let floating = open
        .iter()
        .any(|o| crate::editor::displays::placed_on(o, displays).is_none());
    Some(if open.is_empty() {
        Health::new(
            "Projector: off",
            PillTone::Danger,
            "No projector window is open, so nothing is on the wall",
        )
    } else if !gone.is_empty() {
        Health::new(
            if open.len() == 1 {
                "Projector: unplugged".to_string()
            } else {
                format!("Projector: {} unplugged", gone.join(", "))
            },
            PillTone::Danger,
            "Plug it back in: the picture returns by itself",
        )
    } else if !small.is_empty() {
        Health::new(
            "Projector: not full screen",
            PillTone::Warning,
            format!("{} does not fill its display", small.join(", ")),
        )
    } else if floating {
        Health::new(
            "Projector: in a window",
            PillTone::Warning,
            "It is not on a display of its own: choose one in Rig",
        )
    } else {
        Health::new(
            "Projector: on",
            PillTone::Signal,
            "Its window fills its display",
        )
    })
}

/// The cameras' pills: the main camera's own, then every other camera that is in trouble, by
/// its name. None when the show has no camera.
fn camera_health(editor: &Editor, hub: &CameraHub) -> Vec<Health> {
    let slots = editor.project.camera.all_slots();
    if slots.is_empty() {
        return Vec::new();
    }
    let main = slots
        .iter()
        .find(|s| s.role == CameraRole::Main)
        .map(lumap_core::project::CameraSlot::hub_key)
        .or_else(|| hub.usual());
    let pill = |name: &str, health: &lumap_sources::camera_hub::Health| {
        Health::new(
            format!("{name}: {}", health.reason.pill()),
            camera_light::tone(health.reason),
            camera_light::more(health),
        )
    };
    let first = main.iter().map(|key| pill("Camera", &hub.health(key)));
    let others = slots
        .iter()
        .filter(|s| main.as_ref() != Some(&s.hub_key()))
        .map(|s| (s, hub.health(&s.hub_key())))
        .filter(|(_, health)| health.reason.is_trouble())
        .map(|(s, health)| pill(&s.name, &health));
    first.chain(others).collect()
}

/// The MIDI pill: the port that is open, and whether the controller is still there. `ports`
/// is the list of ports present now, when it is known.
pub fn midi_health(editor: &Editor, ports: Option<&[String]>) -> Health {
    let mapped = editor.project.midi.mappings.len();
    if let Some(error) = &editor.midi_error {
        return Health::new("MIDI: did not open", PillTone::Danger, error.clone());
    }
    let open = editor
        .midi
        .as_ref()
        .map(lumap_control::midi::MidiListener::name);
    match open {
        Some(name) if ports.is_some_and(|all| !all.iter().any(|p| p == name)) => Health::new(
            "MIDI: unplugged",
            PillTone::Danger,
            format!("{name} is no longer connected"),
        ),
        Some(name) => Health::new(
            format!("MIDI: {name}"),
            PillTone::Signal,
            editor.last_midi.map_or_else(
                || "No message yet".to_string(),
                |e| {
                    format!(
                        "Last message: {} = {}",
                        super::midi::key_label(e.key),
                        e.value
                    )
                },
            ),
        ),
        None if mapped > 0 => Health::new(
            "MIDI: not connected",
            PillTone::Warning,
            format!("{mapped} mapped, but no MIDI port is open"),
        ),
        None => Health::new("MIDI: off", PillTone::Neutral, "No MIDI port is open"),
    }
}

/// The OSC pill: listening, off, or why it does not listen.
pub fn osc_health(editor: &Editor) -> Health {
    if let Some(error) = &editor.osc_error {
        return Health::new("OSC: not listening", PillTone::Danger, error.clone());
    }
    match &editor.osc {
        Some(server) => Health::new(
            format!("OSC: port {}", server.local_addr().port()),
            PillTone::Signal,
            format!("Listening for OSC on {}", server.local_addr()),
        ),
        None => Health::new("OSC: off", PillTone::Neutral, "OSC is switched off"),
    }
}

/// Everything else: the remote, the songs' player and power saving.
fn other_health(editor: &Editor) -> Vec<Health> {
    let mut out = vec![match editor.remote_url() {
        Some(_) => Health::new("Remote: on", PillTone::Signal, "The phone remote is on"),
        None => Health::new("Remote: off", PillTone::Neutral, "The phone remote is off"),
    }];
    if !editor.project.soundtrack.is_empty() {
        out.push(if editor.jukebox.can_play() {
            Health::new(
                "Sound: ready",
                PillTone::Signal,
                "The songs' player is there",
            )
        } else {
            Health::new(
                "Sound: no player",
                PillTone::Danger,
                "The music needs ffplay beside ffmpeg, and lumap cannot find it",
            )
        });
    }
    if editor.power.laptop_low {
        out.push(Health::new(
            "Power: battery low",
            PillTone::Danger,
            editor.power.reason,
        ));
    } else if editor.power.eco_active {
        out.push(Health::new(
            "Power: Eco",
            PillTone::Warning,
            editor.power.reason,
        ));
    }
    out
}

/// What a controller last did, so a fader that is moved is seen to arrive: the last MIDI
/// message, and the last change any controller made (OSC, MIDI, the phone, a live fader).
/// `None` until something has arrived.
pub fn activity(editor: &Editor) -> Option<String> {
    let midi = editor
        .last_midi
        .map(|e| format!("MIDI in: {} = {}", super::midi::key_label(e.key), e.value));
    let change = editor
        .last_patch
        .as_ref()
        .map(|p| match p.split_once(" = ") {
            Some((address, value)) => {
                let what = lumap_session::plain_words::address(address);
                format!("Last change: {what} = {value}")
            }
            None => format!("Last change: {p}"),
        });
    match (midi, change) {
        (Some(midi), Some(change)) => Some(format!("{midi} · {change}")),
        (midi, change) => midi.or(change),
    }
}

/// Camera, MIDI, OSC, remote, sound and power, each as a pill, then what a controller last
/// did. Outside a live show a pill opens the controllers, and the top bar speaks for the
/// projectors; live, theirs comes first.
fn health(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &PanelState,
    ctx: &BusCtx<'_>,
    actions: &mut Actions,
) {
    let projector = editor
        .show_mode
        .then(|| projector_health(editor, ctx.monitors))
        .flatten();
    let mut all: Vec<Health> = projector
        .into_iter()
        .chain(camera_health(editor, ctx.hub))
        .collect();
    all.push(midi_health(editor, state.known_midi_ports()));
    all.push(osc_health(editor));
    all.extend(other_health(editor));
    for h in all {
        if editor.show_mode {
            crate::theme::pill_tone(ui, &h.text, h.tone).on_hover_text(h.more);
        } else if crate::theme::interactive_pill(ui, &h.text, h.tone)
            .on_hover_text(format!("{}\nClick to open the controllers.", h.more))
            .clicked()
        {
            actions.open_control_tab = true;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::midimap::{MidiKey, MidiMode};
    use lumap_core::project::demo_project;

    #[test]
    fn the_meter_says_what_it_reads_or_that_there_is_nothing_to_read() {
        assert_eq!(vu_label(None), "VU: no meter");
        assert_eq!(vu_label(Some([0.5, 0.25])), "VU left 50 %, right 25 %");
        assert_eq!(
            vu_label(Some([7.0, -1.0])),
            "VU left 100 %, right 0 %",
            "out of range is clamped"
        );
    }

    #[test]
    fn the_projectors_pill_tells_the_truth() {
        let display = |name: &str, x: i32| MonitorInfo {
            name: name.into(),
            x,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
        };
        let laptop = vec![display("D1", 0)];
        let both = vec![display("D1", 0), display("D2", 1920)];
        let mut e = Editor::new(demo_project(), None);
        let says = |e: &Editor, on: &[MonitorInfo]| {
            let h = projector_health(e, on).unwrap();
            (h.text, h.tone)
        };
        assert_eq!(says(&e, &both).0, "Projector: off");
        e.project.output_mut("left").unwrap().placement = Some(lumap_core::project::Placement {
            monitor: "D2".into(),
            x: 1920,
            y: 0,
        });
        e.open_outputs = vec!["left".into()];
        assert_eq!(
            says(&e, &both),
            ("Projector: on".to_string(), PillTone::Signal)
        );
        assert_eq!(
            says(&e, &laptop),
            ("Projector: unplugged".to_string(), PillTone::Danger)
        );
        e.windows_not_fullscreen.insert("left".into());
        assert_eq!(says(&e, &both).0, "Projector: not full screen");
        e.windows_not_fullscreen.clear();
        // One of two: it is named. One without a display is only a window.
        e.project.output_mut("right").unwrap().placement = None;
        e.open_outputs.push("right".into());
        assert_eq!(says(&e, &laptop).0, "Projector: left unplugged");
        assert_eq!(says(&e, &both).0, "Projector: in a window");
        e.project.outputs.clear();
        assert_eq!(projector_health(&e, &both), None);
    }

    #[test]
    fn midi_and_osc_health_tell_off_from_trouble() {
        let mut e = Editor::new(demo_project(), None);
        let midi = midi_health(&e, None);
        assert_eq!(
            (midi.text.as_str(), midi.tone),
            ("MIDI: off", PillTone::Neutral)
        );
        e.project.midi.learn(
            MidiKey::Cc {
                channel: 0,
                controller: 7,
            },
            "/show/master",
            MidiMode::Fader,
        );
        let midi = midi_health(&e, Some(&[]));
        assert_eq!(midi.text, "MIDI: not connected");
        assert_eq!(midi.tone, PillTone::Warning);
        assert_eq!(midi.more, "1 mapped, but no MIDI port is open");
        e.midi_error = Some("no such port".into());
        let midi = midi_health(&e, None);
        assert_eq!(
            (midi.text.as_str(), midi.tone),
            ("MIDI: did not open", PillTone::Danger)
        );
        assert_eq!(midi.more, "no such port");

        let osc = osc_health(&e);
        assert_eq!(
            (osc.text.as_str(), osc.tone),
            ("OSC: off", PillTone::Neutral)
        );
        let port = e.start_ephemeral_osc();
        let osc = osc_health(&e);
        assert_eq!(osc.text, format!("OSC: port {port}"));
        assert_eq!(osc.tone, PillTone::Signal);
        assert!(
            osc.more.starts_with("Listening for OSC on "),
            "{}",
            osc.more
        );
        e.osc_error = Some("port 9000 is taken".into());
        let osc = osc_health(&e);
        assert_eq!(osc.text, "OSC: not listening");
        assert_eq!(osc.tone, PillTone::Danger);
    }

    #[test]
    fn the_strip_says_what_a_controller_last_did() {
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(activity(&e), None, "nothing has arrived");
        let key = MidiKey::Cc {
            channel: 0,
            controller: 7,
        };
        // A control nothing is mapped to is still seen to arrive.
        e.handle_midi_event(lumap_core::midimap::MidiEvent { key, value: 64 }, 0.0);
        assert_eq!(
            activity(&e).as_deref(),
            Some("MIDI in: CC 7 · channel 1 = 64")
        );
        // Mapped, it changes the show, and the change is said too.
        e.project.midi.learn(key, "/show/master", MidiMode::Fader);
        e.handle_midi_event(lumap_core::midimap::MidiEvent { key, value: 0 }, 0.0);
        assert_eq!(
            activity(&e).as_deref(),
            Some("MIDI in: CC 7 · channel 1 = 0 · Last change: Master = 0.00")
        );
        // A change with no MIDI behind it stands alone.
        e.last_midi = None;
        assert_eq!(activity(&e).as_deref(), Some("Last change: Master = 0.00"));
    }

    #[test]
    fn power_and_remote_are_said_and_the_player_only_when_there_are_songs() {
        let mut e = Editor::new(demo_project(), None);
        let texts =
            |e: &Editor| -> Vec<String> { other_health(e).into_iter().map(|h| h.text).collect() };
        assert_eq!(texts(&e), ["Remote: off"]);
        e.power.eco_active = true;
        assert_eq!(texts(&e), ["Remote: off", "Power: Eco"]);
        e.power.laptop_low = true;
        assert_eq!(texts(&e), ["Remote: off", "Power: battery low"]);
        e.start_ephemeral_remote();
        let health = other_health(&e);
        assert_eq!(health[0].text, "Remote: on");
        let tok = e.remote.as_ref().unwrap().token().clone();
        assert!(!health[0].more.contains(&tok));
        assert!(!health[0].more.contains("?token="));
    }

    #[test]
    fn stop_all_offers_take_it_back_then_start_again_and_scrub() {
        use egui_kittest::kittest::Queryable;
        use lumap_core::cues::Cue;
        use std::collections::BTreeMap;

        let out = lumap_sources::audio::player::FakeOut::new(0.0);
        let mut e = Editor::new(demo_project(), None);
        e.jukebox = lumap_session::jukebox::Jukebox::new(Arc::new(out.clone()));
        e.project.soundtrack.tracks = vec![lumap_core::soundtrack::Track {
            path: "a.flac".into(),
            title: "Opening".into(),
            seconds: 180.0,
        }];
        e.project.cues = vec![
            Cue {
                id: "c1".into(),
                name: "Part 1".into(),
                fade_seconds: 0.0,
                follow_seconds: Some(120.0),
                wait_for_go: false,
                role: None,
                values: BTreeMap::new(),
            },
            Cue {
                id: "c2".into(),
                name: "Part 2".into(),
                fade_seconds: 0.0,
                follow_seconds: None,
                wait_for_go: false,
                role: None,
                values: BTreeMap::new(),
            },
        ];
        e.cue_go(0, 0.0);
        out.set_now(0.0);
        e.tick_cues(0.0);
        out.set_now(102.0);
        e.tick_cues(102.0);

        let now = Arc::new(std::sync::Mutex::new(102.0_f64));
        let now_ui = Arc::clone(&now);
        let mut h = egui_kittest::Harness::new_ui_state(
            move |ui, editor: &mut Editor| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                    ui.ctx().request_repaint();
                    return;
                }
                let t = *now_ui.lock().unwrap();
                ui.horizontal_wrapped(|ui| transport(ui, editor, t));
            },
            e,
        );
        h.run_steps(2);
        h.get_by_label("Stop all").click();
        h.run_steps(2);
        assert_eq!(h.state().status, "Stopped at 1:42. Take it back?");
        assert!(h.query_by_label("Take it back").is_some());

        // Clicking Take it back resumes cues and song from 1:42.
        h.get_by_label("Take it back").click();
        h.run_steps(2);
        assert!(h.state().show_running());
        assert!(h.state().jukebox.playing());
        assert!((h.state().transport(102.0).unwrap().elapsed - 102.0).abs() < 1e-6);

        // Stop again and wait past 10 s: Start again from here + scrub appear.
        h.get_by_label("Stop all").click();
        *now.lock().unwrap() = 113.0;
        h.run_steps(2);
        assert!(h.query_by_label("Take it back").is_none());
        assert!(h.query_by_label("Start again from here").is_some());
        assert!(h.query_by_label(super::super::scrub::SCRUB_LABEL).is_some());
    }
}
