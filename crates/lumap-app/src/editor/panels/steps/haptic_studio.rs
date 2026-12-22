//! The haptic clip studio: pick a clip (a preset or one saved with the show), shape its
//! keyframes on the waveform (add, drag, delete), set its pulse rate and duty cycle, see both
//! motors' curves, play it on Player 1 and save it with the show.

// Times are milliseconds under `MAX_RUMBLE_MS` and screen sizes are small: exact in `f32`.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use super::super::super::Editor;
use super::super::missing;
use eframe::egui::{self, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use lumap_core::game::{clean_clip_name, MAX_RUMBLE_MS};
use lumap_core::haptics::{Ease, HapticClip, CLIP_PRESETS, MAX_RATE_HZ};
use lumap_session::state::pads::PadTarget;
use std::time::Instant;

/// The studio's collapsing header.
pub const STUDIO: &str = "Haptic clip studio";
/// The preset menu's label.
pub const CLIP_PRESET: &str = "Clip preset";
/// Plays the clip.
pub const PLAY_CLIP: &str = "Play clip";
/// Stops it.
pub const STOP_CLIP: &str = "Stop clip";
/// The pulse rate slider's label.
pub const CLIP_RATE: &str = "Clip pulse rate";
/// The duty slider's label.
pub const CLIP_DUTY: &str = "Clip duty";
/// The waveform, where keyframes are dragged and double-clicked in.
pub const WAVEFORM: &str = "Clip waveform";
/// Adds a keyframe after the selected one.
pub const ADD_KEY: &str = "Add keyframe";
/// Deletes the selected keyframe.
pub const DELETE_KEY: &str = "Delete keyframe";
/// The selected keyframe's time.
pub const KEY_TIME: &str = "Keyframe time";
/// The selected keyframe's heavy motor strength.
pub const KEY_HEAVY: &str = "Keyframe heavy motor";
/// The selected keyframe's light motor strength.
pub const KEY_LIGHT: &str = "Keyframe light motor";
/// How the selected keyframe is reached.
pub const KEY_EASE: &str = "Keyframe ease";
/// The name a clip is saved under.
pub const CLIP_NAME: &str = "Clip name";
/// Saves the clip with the show.
pub const SAVE_CLIP: &str = "Save clip with the show";
/// Removes the saved clip picked in the menu.
pub const REMOVE_CLIP: &str = "Remove saved clip";

/// How near (in points) a press must land to pick up a keyframe handle.
const PICK_RADIUS: f32 = 10.0;

/// The studio's own UI state, kept in egui's memory: the selected key, the handle being
/// dragged and the name being typed.
#[derive(Debug, Clone, Default)]
struct StudioUi {
    selected: Option<usize>,
    dragging: Option<(usize, Motor)>,
    name: String,
}

/// Which motor's handle of a keyframe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Motor {
    Heavy,
    Light,
}

/// The pulse rate a steady clip gets from the button beside its duty.
const FIRST_RATE_HZ: f32 = 8.0;
/// The step the duty waits for.
const PULSE: (&str, &str, &str) = (
    "This clip does not pulse.",
    "Pulse 8 times a second",
    "Sets the clip's pulse rate to 8 Hz. Slide it back to 0 for a steady clip.",
);

/// The menu's name for entry `i`: a preset, then the show's saved clips.
fn entry_name(editor: &Editor, i: usize) -> Option<String> {
    CLIP_PRESETS.get(i).map(|n| (*n).to_string()).or_else(|| {
        editor
            .project
            .game
            .haptic_clips
            .get(i - CLIP_PRESETS.len())
            .map(|c| c.name.clone())
    })
}

/// Draws the studio.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor) {
    egui::CollapsingHeader::new(STUDIO)
        .default_open(false)
        .show(ui, |ui| body(ui, editor));
}

fn body(ui: &mut egui::Ui, editor: &mut Editor) {
    let mem_id = ui.make_persistent_id("haptic-studio-ui");
    let mut st: StudioUi = ui.data_mut(|d| d.get_temp(mem_id)).unwrap_or_default();
    let mut studio = editor.game.pads.studio.clone();
    let mut pick = studio.preset;
    let entries = CLIP_PRESETS.len() + editor.project.game.haptic_clips.len();
    egui::ComboBox::from_label(CLIP_PRESET)
        .selected_text(entry_name(editor, pick).unwrap_or_else(|| "Clip".into()))
        .show_ui(ui, |ui| {
            for i in 0..entries {
                let name = entry_name(editor, i).unwrap_or_default();
                let shown = if i < CLIP_PRESETS.len() {
                    name
                } else {
                    format!("{name} (saved)")
                };
                ui.selectable_value(&mut pick, i, shown);
            }
        });
    if pick != studio.preset {
        let clip = match CLIP_PRESETS.get(pick) {
            Some(n) => HapticClip::preset(n),
            None => editor
                .project
                .game
                .haptic_clips
                .get(pick - CLIP_PRESETS.len())
                .map(|c| c.clip.clone()),
        };
        if let Some(clip) = clip {
            studio.preset = pick;
            studio.clip = clip;
            st.selected = None;
            st.dragging = None;
            if pick >= CLIP_PRESETS.len() {
                st.name = entry_name(editor, pick).unwrap_or_default();
            }
        }
    }
    let mut rate = studio.clip.rate_hz;
    let mut duty = (studio.clip.duty * 100.0).round();
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label(RichText::new(CLIP_RATE).small());
        ui.add(
            egui::Slider::new(&mut rate, 0.0..=MAX_RATE_HZ)
                .step_by(0.5)
                .suffix(" Hz"),
        )
        .labelled_by(lbl.id)
        .on_hover_text("0 Hz: the curves alone. Above: the motors pulse on and off.");
        let lbl = ui.label(RichText::new(CLIP_DUTY).small());
        ui.add_enabled(
            rate > 0.0,
            egui::Slider::new(&mut duty, 5.0..=100.0).suffix("%"),
        )
        .labelled_by(lbl.id)
        .on_hover_text("How much of each pulse the motors are on.")
        .on_disabled_hover_text("Set a pulse rate first: duty shapes each pulse.");
    });
    // The clip on the bench is not in the show until it is saved: this is free during one.
    if rate <= 0.0 && missing::fix_unless(ui, None, PULSE, "set how long each pulse is") {
        rate = FIRST_RATE_HZ;
    }
    studio.clip = HapticClip::new(studio.clip.keys.clone(), rate, duty / 100.0);
    let playhead = editor.game.pads.clip.as_ref().map(|c| {
        Instant::now()
            .saturating_duration_since(c.started)
            .as_millis() as f32
    });
    st.selected = st.selected.filter(|i| *i < studio.clip.keys.len());
    waveform(ui, &mut studio.clip, &mut st, playhead);
    key_row(ui, &mut studio.clip, &mut st);
    save_row(ui, editor, &mut studio, &mut st);
    play_row(ui, editor, &studio);
    editor.game.pads.studio = studio;
    ui.data_mut(|d| d.insert_temp(mem_id, st));
}

/// Where the waveform puts times and strengths: the clip fills four fifths of the width, so
/// there is room on the right to drag a key or double-click a new one past the end.
struct Scale {
    rect: Rect,
    span_ms: f32,
}

impl Scale {
    fn new(rect: Rect, clip: &HapticClip) -> Self {
        Self {
            rect,
            span_ms: (clip.length_ms() as f32 * 1.25).max(250.0),
        }
    }

    fn x(&self, ms: f32) -> f32 {
        self.rect.min.x + self.rect.width() * (ms / self.span_ms)
    }

    fn y(&self, v: f32) -> f32 {
        self.rect.max.y - 4.0 - (self.rect.height() - 8.0) * v
    }

    fn ms(&self, x: f32) -> u32 {
        let t = (x - self.rect.min.x) / self.rect.width().max(1.0) * self.span_ms;
        (t.round().max(0.0) as u32).min(MAX_RUMBLE_MS)
    }

    fn v(&self, y: f32) -> f32 {
        ((self.rect.max.y - 4.0 - y) / (self.rect.height() - 8.0).max(1.0)).clamp(0.0, 1.0)
    }

    fn handle(&self, clip: &HapticClip, i: usize, m: Motor) -> Pos2 {
        let k = clip.keys[i];
        let v = if m == Motor::Heavy { k.left } else { k.right };
        Pos2::new(self.x(k.at_ms as f32), self.y(v))
    }

    /// The handle nearest `p` within [`PICK_RADIUS`].
    fn pick(&self, clip: &HapticClip, p: Pos2) -> Option<(usize, Motor)> {
        (0..clip.keys.len())
            .flat_map(|i| [(i, Motor::Heavy), (i, Motor::Light)])
            .map(|(i, m)| ((i, m), self.handle(clip, i, m).distance(p)))
            .filter(|(_, d)| *d <= PICK_RADIUS)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(h, _)| h)
    }
}

/// Both motors' curves across the clip with a handle on each keyframe: the heavy motor
/// filled in signal (a solid dot), the light motor as a line (a ring). Press a handle to
/// select its key, drag it to move the key in time and strength, double-click the empty
/// waveform to add a key there.
fn waveform(ui: &mut egui::Ui, clip: &mut HapticClip, st: &mut StudioUi, playhead: Option<f32>) {
    let w = ui.available_width().clamp(160.0, 360.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 72.0), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, WAVEFORM));
    let f = Scale::new(rect, clip);
    if resp.drag_started() {
        let origin = ui
            .input(|i| i.pointer.press_origin())
            .or_else(|| resp.interact_pointer_pos());
        st.dragging = origin.and_then(|o| f.pick(clip, o));
        if let Some((i, _)) = st.dragging {
            st.selected = Some(i);
        }
    }
    if resp.dragged() {
        if let (Some((i, m)), Some(p)) = (st.dragging, resp.interact_pointer_pos()) {
            if let Some(k) = clip.keys.get(i).copied() {
                let v = f.v(p.y);
                let (l, r) = if m == Motor::Heavy {
                    (v, k.right)
                } else {
                    (k.left, v)
                };
                let at = clip.set_key(i, f.ms(p.x), l, r);
                st.dragging = at.map(|j| (j, m));
                st.selected = at;
            }
        }
    }
    if resp.drag_stopped() {
        st.dragging = None;
    }
    if resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            st.selected = f.pick(clip, p).map(|(i, _)| i);
        }
    }
    if resp.double_clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            if f.pick(clip, p).is_none() {
                st.selected = clip.insert_key(f.ms(p.x));
            }
        }
    }
    paint(ui, &Scale::new(rect, clip), clip, st.selected, playhead);
    ui.label(
        RichText::new(
            "Thick line and dots: heavy motor (left). Thin line and rings: light motor \
             (right). Drag a dot or ring to move its keyframe; double-click to add one.",
        )
        .weak()
        .small(),
    );
}

fn paint(ui: &egui::Ui, f: &Scale, clip: &HapticClip, selected: Option<usize>, ph: Option<f32>) {
    let p = ui.painter();
    p.rect_filled(f.rect, CornerRadius::same(4), crate::theme::INK);
    let len = clip.length_ms() as f32;
    let samples = clip.samples(96);
    let n = (samples.len() - 1).max(1) as f32;
    let at = |i: usize, v: f32| Pos2::new(f.x(len * i as f32 / n), f.y(v));
    let heavy: Vec<Pos2> = samples
        .iter()
        .enumerate()
        .map(|(i, s)| at(i, s.0))
        .collect();
    let light: Vec<Pos2> = samples
        .iter()
        .enumerate()
        .map(|(i, s)| at(i, s.1))
        .collect();
    p.add(egui::Shape::line(
        heavy,
        Stroke::new(2.0, crate::theme::SIGNAL),
    ));
    p.add(egui::Shape::line(
        light,
        Stroke::new(1.0, crate::theme::TEXT),
    ));
    for i in 0..clip.keys.len() {
        let chosen = selected == Some(i);
        let ring = if chosen {
            Stroke::new(2.0, crate::theme::TEXT)
        } else {
            Stroke::new(1.0, crate::theme::MUTED)
        };
        p.circle(
            f.handle(clip, i, Motor::Heavy),
            if chosen { 5.5 } else { 4.5 },
            crate::theme::SIGNAL,
            ring,
        );
        p.circle_stroke(f.handle(clip, i, Motor::Light), 4.0, ring);
    }
    if let Some(ms) = ph {
        let x = f.x(ms.clamp(0.0, len));
        p.line_segment(
            [Pos2::new(x, f.rect.min.y), Pos2::new(x, f.rect.max.y)],
            Stroke::new(1.0, crate::theme::MUTED),
        );
    }
}

/// Add and delete a keyframe, and the selected one's time, strengths and ease.
fn key_row(ui: &mut egui::Ui, clip: &mut HapticClip, st: &mut StudioUi) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(ADD_KEY)
            .on_hover_text("Adds a keyframe after the selected one (or at the end).")
            .clicked()
        {
            if let Some(i) = clip.add_key_after(st.selected) {
                st.selected = Some(i);
            }
        }
        let can_delete = st.selected.is_some() && clip.keys.len() > 1;
        if ui
            .add_enabled(can_delete, crate::theme::danger(DELETE_KEY))
            .on_disabled_hover_text("Select a keyframe on the waveform first; a clip keeps one.")
            .clicked()
        {
            if let Some(i) = st.selected.take() {
                clip.remove_key(i);
            }
        }
        ui.label(
            RichText::new(lumap_core::words::count(clip.keys.len(), "keyframe"))
                .weak()
                .small(),
        );
    });
    let Some(i) = st.selected else {
        return;
    };
    let Some(k) = clip.keys.get(i).copied() else {
        return;
    };
    let (mut at, mut heavy, mut light) =
        (k.at_ms, (k.left * 100.0).round(), (k.right * 100.0).round());
    let mut ease = k.ease;
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label(RichText::new(KEY_TIME).small());
        ui.add(
            egui::DragValue::new(&mut at)
                .range(0..=MAX_RUMBLE_MS)
                .suffix(" ms"),
        )
        .labelled_by(lbl.id);
        let lbl = ui.label(RichText::new(KEY_HEAVY).small());
        ui.add(
            egui::DragValue::new(&mut heavy)
                .range(0.0..=100.0)
                .suffix("%"),
        )
        .labelled_by(lbl.id);
        let lbl = ui.label(RichText::new(KEY_LIGHT).small());
        ui.add(
            egui::DragValue::new(&mut light)
                .range(0.0..=100.0)
                .suffix("%"),
        )
        .labelled_by(lbl.id);
        egui::ComboBox::from_label(KEY_EASE)
            .selected_text(ease_name(ease))
            .show_ui(ui, |ui| {
                for e in [Ease::Step, Ease::Linear, Ease::Smooth] {
                    ui.selectable_value(&mut ease, e, ease_name(e));
                }
            });
    });
    let (l, r) = (heavy / 100.0, light / 100.0);
    if at != k.at_ms || (l - k.left).abs() > 1e-4 || (r - k.right).abs() > 1e-4 {
        st.selected = clip.set_key(i, at, l, r);
    }
    if ease != k.ease {
        if let Some(j) = st.selected {
            clip.set_key_ease(j, ease);
        }
    }
}

/// How a keyframe is reached, in words.
fn ease_name(e: Ease) -> &'static str {
    match e {
        Ease::Step => "Step",
        Ease::Linear => "Ramp",
        Ease::Smooth => "Smooth",
    }
}

/// The name field, "Save clip with the show" and, for a saved clip, "Remove saved clip".
fn save_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    studio: &mut lumap_session::state::pads::StudioClip,
    st: &mut StudioUi,
) {
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label(RichText::new(CLIP_NAME).small());
        ui.add(
            egui::TextEdit::singleline(&mut st.name)
                .desired_width(140.0)
                .hint_text("Door slam"),
        )
        .labelled_by(lbl.id);
        let name = clean_clip_name(&st.name);
        let can = name.is_some() && !studio.clip.keys.is_empty() && !editor.show_mode;
        if ui
            .add_enabled(can, egui::Button::new(SAVE_CLIP))
            .on_hover_text(
                "Keeps this clip in the show under its name (a clip of that name is replaced).",
            )
            .on_disabled_hover_text("Give the clip a name first (not during a show).")
            .clicked()
        {
            let clip = studio.clip.clone();
            let mut at = None;
            if let Some(n) = &name {
                editor.game_settings_live(true, |g| at = g.save_clip(n, clip));
            }
            if let Some(i) = at {
                studio.preset = CLIP_PRESETS.len() + i;
                editor.status =
                    format!("Saved the clip {} with the show.", name.unwrap_or_default());
            }
        }
        let saved = studio
            .preset
            .checked_sub(CLIP_PRESETS.len())
            .and_then(|i| editor.project.game.haptic_clips.get(i))
            .map(|c| c.name.clone());
        if let Some(saved) = saved {
            if ui
                .add_enabled(!editor.show_mode, crate::theme::danger(REMOVE_CLIP))
                .on_hover_text("Takes this clip out of the show.")
                .on_disabled_hover_text("A clip cannot be removed during the show.")
                .clicked()
            {
                editor.game_settings_live(true, |g| {
                    g.remove_clip(&saved);
                });
                studio.preset = 1;
            }
        }
    });
}

fn play_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    studio: &lumap_session::state::pads::StudioClip,
) {
    ui.horizontal_wrapped(|ui| {
        let can = editor.project.game.vibration && !editor.project.blackout;
        if ui
            .add_enabled(can, egui::Button::new(PLAY_CLIP))
            .on_hover_text("Plays the clip on Player 1, at the vibration strength.")
            .on_disabled_hover_text(if editor.project.blackout {
                "Blackout is on: clear it to play a clip."
            } else {
                "Tick Vibration to play a clip."
            })
            .clicked()
        {
            editor.play_haptic_clip(studio.clip.clone(), PadTarget::Player);
        }
        if ui.button(STOP_CLIP).clicked() {
            editor.stop_haptic_clip();
        }
        let tail = match CLIP_PRESETS.get(studio.preset) {
            Some(n) => format!(
                "Games play it with /game/rumble clip:{}",
                n.to_ascii_lowercase()
            ),
            None => "Saved with the show.".to_string(),
        };
        ui.label(
            RichText::new(format!("{} ms. {tail}", studio.clip.length_ms()))
                .weak()
                .small(),
        );
    });
    if editor.project.game.vibration {
        missing::blackout(ui, editor, "play a clip");
    } else {
        missing::vibration(ui, editor, "play a clip");
    }
}
