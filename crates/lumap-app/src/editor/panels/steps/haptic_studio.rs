//! The haptic clip studio: pick a clip, set its pulse rate and duty cycle, see both motors'
//! curves, and play it on Player 1.

use super::super::super::Editor;
use eframe::egui::{self, CornerRadius, Pos2, RichText, Sense, Stroke, Vec2};
use lumap_core::haptics::{HapticClip, CLIP_PRESETS, MAX_RATE_HZ};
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

/// Draws the studio.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor) {
    egui::CollapsingHeader::new(STUDIO)
        .default_open(false)
        .show(ui, |ui| body(ui, editor));
}

fn body(ui: &mut egui::Ui, editor: &mut Editor) {
    let mut studio = editor.game.pads.studio.clone();
    let mut preset = studio.preset;
    egui::ComboBox::from_label(CLIP_PRESET)
        .selected_text(CLIP_PRESETS.get(preset).copied().unwrap_or("Clip"))
        .show_ui(ui, |ui| {
            for (i, name) in CLIP_PRESETS.iter().enumerate() {
                ui.selectable_value(&mut preset, i, *name);
            }
        });
    if preset != studio.preset {
        if let Some(clip) = CLIP_PRESETS.get(preset).and_then(|n| HapticClip::preset(n)) {
            studio.preset = preset;
            studio.clip = clip;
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
    studio.clip = HapticClip::new(studio.clip.keys.clone(), rate, duty / 100.0);
    let playhead = editor.game.pads.clip.as_ref().map(|c| {
        #[allow(clippy::cast_precision_loss)]
        let ms = Instant::now()
            .saturating_duration_since(c.started)
            .as_millis() as f32;
        ms
    });
    waveform(ui, &studio.clip, playhead);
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
        ui.label(
            RichText::new(format!(
                "{} ms. Games play it with /game/rumble clip:{}",
                studio.clip.length_ms(),
                CLIP_PRESETS
                    .get(studio.preset)
                    .map_or(String::new(), |n| n.to_ascii_lowercase())
            ))
            .weak()
            .small(),
        );
    });
    editor.game.pads.studio = studio;
}

/// Both motors' curves across the clip: the heavy motor filled in signal, the light motor as a
/// line, the playhead while it plays.
fn waveform(ui: &mut egui::Ui, clip: &HapticClip, playhead_ms: Option<f32>) {
    let w = ui.available_width().clamp(160.0, 320.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 56.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(4), crate::theme::INK);
    let samples = clip.samples(96);
    #[allow(clippy::cast_precision_loss)]
    let at = |i: usize, v: f32| {
        Pos2::new(
            rect.min.x + rect.width() * i as f32 / (samples.len() - 1).max(1) as f32,
            rect.max.y - 3.0 - (rect.height() - 6.0) * v,
        )
    };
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
    if let Some(ms) = playhead_ms {
        #[allow(clippy::cast_precision_loss)]
        let len = clip.length_ms().max(1) as f32;
        let x = rect.min.x + rect.width() * (ms / len).clamp(0.0, 1.0);
        p.line_segment(
            [Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)],
            Stroke::new(1.0, crate::theme::MUTED),
        );
    }
    ui.label(
        RichText::new("Thick line: heavy motor (left). Thin line: light motor (right).")
            .weak()
            .small(),
    );
}
