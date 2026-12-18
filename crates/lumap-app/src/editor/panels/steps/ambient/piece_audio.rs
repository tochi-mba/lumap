//! Progressive-disclosure "Piece audio & chimes" inspector section for Clocks, Timers,
//! Memory Pins, Widgets, and Ambient pieces.

use crate::theme::{self, PillTone};
use eframe::egui::{self, RichText};
use lumap_core::piece_audio::{
    ChimeBellStyle, ChimeInterval, ClockTickStyle, HourStrikeMode, MinuteCueStyle,
    PieceAudioConfig, PieceAudioPreset,
};

/// Preview action requested by clicking one of the test buttons inside [`piece_audio_section`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceAudioPreview {
    /// Play a sample second-hand tick (`Test tick`).
    Tick,
    /// Play a sample minute-hand transition detent (`Test minute`).
    Minute,
    /// Play a sample bell chime (`Test chime`).
    Chime,
}

/// Outcome returned by [`piece_audio_section`] for undo/drag coalescing and audio preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PieceAudioUiResult {
    /// True when any field of `PieceAudioConfig` changed this frame.
    pub changed: bool,
    /// True when the change was a discrete button/checkbox/combo edit (commit undo immediately).
    pub discrete: bool,
    /// Optional preview sound requested by clicking `Test tick`, `Test minute`, or `Test chime`.
    pub preview: Option<PieceAudioPreview>,
}

/// Renders the progressive-disclosure **"Piece audio & chimes"** section for `cfg`.
pub fn piece_audio_section(
    ui: &mut egui::Ui,
    id_salt: &str,
    cfg: &mut PieceAudioConfig,
    is_timer_or_pin: bool,
) -> PieceAudioUiResult {
    let mut res = PieceAudioUiResult::default();
    let header_id = ui.make_persistent_id(("lumap-piece-audio-header", id_salt));

    ui.horizontal_wrapped(|ui| {
        let tone = if cfg.enabled && cfg.preset != PieceAudioPreset::Silent {
            PillTone::Signal
        } else {
            PillTone::Neutral
        };
        theme::pill_tone(ui, cfg.preset.label(), tone)
            .on_hover_text("Current horology and chime profile for this piece.");
    });

    egui::CollapsingHeader::new("Piece audio & chimes")
        .id_salt(header_id)
        .default_open(false)
        .show(ui, |ui| {
            preset_row(ui, id_salt, cfg, &mut res);
            if cfg.preset == PieceAudioPreset::Silent && !cfg.enabled {
                ui.label(
                    RichText::new(
                        "Pick a preset above to enable synced ticks, minute cues, or chimes.",
                    )
                    .weak()
                    .small(),
                );
                return;
            }
            preview_buttons_row(ui, id_salt, cfg, &mut res);
            ui.add_space(4.0);
            horology_grid(ui, id_salt, cfg, &mut res);
            options_and_quiet_window(ui, id_salt, cfg, is_timer_or_pin, &mut res);
            if cfg.preset == PieceAudioPreset::Custom {
                custom_paths_grid(ui, id_salt, cfg, &mut res);
            }
        });

    res
}

fn preset_row(
    ui: &mut egui::Ui,
    id_salt: &str,
    cfg: &mut PieceAudioConfig,
    res: &mut PieceAudioUiResult,
) {
    ui.label(RichText::new("Preset").weak().small());
    ui.horizontal_wrapped(|ui| {
        for preset in PieceAudioPreset::ALL {
            let active = cfg.preset == preset;
            let r = theme::choice(ui, active, preset.label()).on_hover_text(preset_hint(preset));
            let a11y = if id_salt.is_empty() {
                preset.label().to_string()
            } else {
                format!("{} ({id_salt})", preset.label())
            };
            r.widget_info({
                let name = a11y.clone();
                move || egui::WidgetInfo::selected(egui::Role::Button, true, active, name.clone())
            });
            if r.clicked() && !active {
                cfg.apply_preset(preset);
                res.changed = true;
                res.discrete = true;
            }
        }
    });
}

const fn preset_hint(preset: PieceAudioPreset) -> &'static str {
    match preset {
        PieceAudioPreset::Silent => "Turn off all synced ticks, minute cues, and chimes.",
        PieceAudioPreset::SoftQuartz => "Gentle quartz second click and soft hourly chime.",
        PieceAudioPreset::Grandfather => {
            "Warm pendulum tick/tock, brass minute detent, and quarter-hour chimes."
        }
        PieceAudioPreset::ChurchBells => "Mechanical escapement and 1-12 counting church bells.",
        PieceAudioPreset::ZenBowl => "Soft pulse and temple singing bowl every 30 minutes.",
        PieceAudioPreset::Custom => "Choose each slot freely and attach custom audio files.",
    }
}

fn preview_buttons_row(
    ui: &mut egui::Ui,
    id_salt: &str,
    cfg: &mut PieceAudioConfig,
    res: &mut PieceAudioUiResult,
) {
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label("Volume");
        let mut vol_pct = cfg.volume * 100.0;
        let sl = ui
            .add(egui::Slider::new(&mut vol_pct, 0.0..=100.0).suffix(" %"))
            .labelled_by(lbl.id)
            .on_hover_text("Independent piece audio volume before room spatialization.");
        if sl.changed() {
            cfg.volume = (vol_pct / 100.0).clamp(0.0, 1.0);
            res.changed = true;
        }
        if sl.drag_stopped() || sl.lost_focus() {
            res.discrete = true;
        }
    });

    ui.horizontal_wrapped(|ui| {
        for (label, tip, preview_kind) in [
            (
                "Test tick",
                "Preview this piece's alternating second-hand tick.",
                PieceAudioPreview::Tick,
            ),
            (
                "Test minute",
                "Preview this piece's minute transition detent.",
                PieceAudioPreview::Minute,
            ),
            (
                "Test chime",
                "Preview this piece's chime or hour bell.",
                PieceAudioPreview::Chime,
            ),
        ] {
            let btn = ui
                .add(
                    egui::Button::new(label)
                        .small()
                        .min_size(egui::vec2(18.0, 20.0)),
                )
                .on_hover_text(tip);
            let a11y = if id_salt.is_empty() {
                label.to_string()
            } else {
                format!("{label} ({id_salt})")
            };
            btn.widget_info({
                let name = a11y;
                move || egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone())
            });
            if btn.clicked() {
                res.preview = Some(preview_kind);
            }
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IntervalKind {
    Off,
    EveryHour,
    Every30Min,
    Every15Min,
    CustomMinutes,
    ScheduledTimes,
}

impl IntervalKind {
    const ALL: [Self; 6] = [
        Self::Off,
        Self::EveryHour,
        Self::Every30Min,
        Self::Every15Min,
        Self::CustomMinutes,
        Self::ScheduledTimes,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::EveryHour => "Every hour",
            Self::Every30Min => "Every 30 min",
            Self::Every15Min => "Every 15 min",
            Self::CustomMinutes => "Custom minutes",
            Self::ScheduledTimes => "Scheduled times",
        }
    }

    fn of(interval: &ChimeInterval) -> Self {
        match interval {
            ChimeInterval::Off => Self::Off,
            ChimeInterval::EveryHour => Self::EveryHour,
            ChimeInterval::Every30Min => Self::Every30Min,
            ChimeInterval::Every15Min => Self::Every15Min,
            ChimeInterval::CustomMinutes(_) => Self::CustomMinutes,
            ChimeInterval::ScheduledTimes(_) => Self::ScheduledTimes,
        }
    }
}

fn horology_grid(
    ui: &mut egui::Ui,
    id_salt: &str,
    cfg: &mut PieceAudioConfig,
    res: &mut PieceAudioUiResult,
) {
    egui::Grid::new(("lumap-piece-audio-grid", id_salt))
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            tick_style_row(ui, id_salt, cfg, res);
            minute_cue_row(ui, id_salt, cfg, res);
            chime_interval_row(ui, id_salt, cfg, res);
            bell_style_row(ui, id_salt, cfg, res);
            strike_mode_row(ui, id_salt, cfg, res);
        });
}

fn tick_style_row(
    ui: &mut egui::Ui,
    id_salt: &str,
    cfg: &mut PieceAudioConfig,
    res: &mut PieceAudioUiResult,
) {
    let lbl = ui.label("Tick style");
    let mut next = cfg.tick_style;
    let combo = egui::ComboBox::from_id_salt(("lumap-pa-tick", id_salt))
        .selected_text(cfg.tick_style.label())
        .show_ui(ui, |ui| {
            for st in ClockTickStyle::ALL {
                ui.selectable_value(&mut next, st, st.label());
            }
        });
    combo.response.widget_info({
        let val = cfg.tick_style.label().to_string();
        move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Tick style");
            info.current_text_value = Some(val.clone());
            info
        }
    });
    combo.response.labelled_by(lbl.id);
    if next != cfg.tick_style {
        cfg.tick_style = next;
        if next == ClockTickStyle::CustomFile {
            cfg.preset = PieceAudioPreset::Custom;
        }
        res.changed = true;
        res.discrete = true;
    }
    ui.end_row();
}

fn minute_cue_row(
    ui: &mut egui::Ui,
    id_salt: &str,
    cfg: &mut PieceAudioConfig,
    res: &mut PieceAudioUiResult,
) {
    let lbl = ui.label("Minute cue");
    let mut next = cfg.minute_cue;
    let combo = egui::ComboBox::from_id_salt(("lumap-pa-minute", id_salt))
        .selected_text(cfg.minute_cue.label())
        .show_ui(ui, |ui| {
            for st in MinuteCueStyle::ALL {
                ui.selectable_value(&mut next, st, st.label());
            }
        });
    combo.response.widget_info({
        let val = cfg.minute_cue.label().to_string();
        move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Minute cue");
            info.current_text_value = Some(val.clone());
            info
        }
    });
    combo.response.labelled_by(lbl.id);
    if next != cfg.minute_cue {
        cfg.minute_cue = next;
        if next == MinuteCueStyle::CustomFile {
            cfg.preset = PieceAudioPreset::Custom;
        }
        res.changed = true;
        res.discrete = true;
    }
    ui.end_row();
}

fn chime_interval_row(
    ui: &mut egui::Ui,
    id_salt: &str,
    cfg: &mut PieceAudioConfig,
    res: &mut PieceAudioUiResult,
) {
    let lbl = ui.label("Chime interval");
    let cur_kind = IntervalKind::of(&cfg.chime_interval);
    let mut next_kind = cur_kind;
    let combo = egui::ComboBox::from_id_salt(("lumap-pa-interval", id_salt))
        .selected_text(cur_kind.label())
        .show_ui(ui, |ui| {
            for k in IntervalKind::ALL {
                ui.selectable_value(&mut next_kind, k, k.label());
            }
        });
    combo.response.widget_info({
        let val = cur_kind.label().to_string();
        move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Chime interval");
            info.current_text_value = Some(val.clone());
            info
        }
    });
    combo.response.labelled_by(lbl.id);
    if next_kind != cur_kind {
        cfg.chime_interval = match next_kind {
            IntervalKind::Off => ChimeInterval::Off,
            IntervalKind::EveryHour => ChimeInterval::EveryHour,
            IntervalKind::Every30Min => ChimeInterval::Every30Min,
            IntervalKind::Every15Min => ChimeInterval::Every15Min,
            IntervalKind::CustomMinutes => ChimeInterval::CustomMinutes(10),
            IntervalKind::ScheduledTimes => ChimeInterval::ScheduledTimes(vec!["09:00".into()]),
        };
        res.changed = true;
        res.discrete = true;
    }
    ui.end_row();

    if let ChimeInterval::CustomMinutes(mins) = &mut cfg.chime_interval {
        let lbl = ui.label("Every minutes");
        let mut m = *mins;
        let dv = ui
            .add(egui::DragValue::new(&mut m).range(1..=720).suffix(" min"))
            .labelled_by(lbl.id);
        if dv.changed() {
            *mins = m;
            res.changed = true;
        }
        if dv.drag_stopped() || dv.lost_focus() {
            res.discrete = true;
        }
        ui.end_row();
    } else if let ChimeInterval::ScheduledTimes(times) = &mut cfg.chime_interval {
        let lbl = ui.label("Scheduled times");
        let mut joined = times.join(", ");
        let te = ui
            .add(egui::TextEdit::singleline(&mut joined).hint_text("09:00, 12:30, 18:00"))
            .labelled_by(lbl.id);
        if te.changed() {
            *times = joined
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            res.changed = true;
        }
        if te.lost_focus() {
            res.discrete = true;
        }
        ui.end_row();
    }
}

fn bell_style_row(
    ui: &mut egui::Ui,
    id_salt: &str,
    cfg: &mut PieceAudioConfig,
    res: &mut PieceAudioUiResult,
) {
    let lbl = ui.label("Bell style");
    let mut next = cfg.bell_style;
    let combo = egui::ComboBox::from_id_salt(("lumap-pa-bell", id_salt))
        .selected_text(cfg.bell_style.label())
        .show_ui(ui, |ui| {
            for st in ChimeBellStyle::ALL {
                ui.selectable_value(&mut next, st, st.label());
            }
        });
    combo.response.widget_info({
        let val = cfg.bell_style.label().to_string();
        move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Bell style");
            info.current_text_value = Some(val.clone());
            info
        }
    });
    combo.response.labelled_by(lbl.id);
    if next != cfg.bell_style {
        cfg.bell_style = next;
        if next == ChimeBellStyle::CustomFile {
            cfg.preset = PieceAudioPreset::Custom;
        }
        res.changed = true;
        res.discrete = true;
    }
    ui.end_row();
}

fn strike_mode_row(
    ui: &mut egui::Ui,
    id_salt: &str,
    cfg: &mut PieceAudioConfig,
    res: &mut PieceAudioUiResult,
) {
    let lbl = ui.label("Hour strike mode");
    let mut next = cfg.hour_strike_mode;
    let combo = egui::ComboBox::from_id_salt(("lumap-pa-strike", id_salt))
        .selected_text(cfg.hour_strike_mode.label())
        .show_ui(ui, |ui| {
            for m in HourStrikeMode::ALL {
                ui.selectable_value(&mut next, m, m.label());
            }
        });
    combo.response.widget_info({
        let val = cfg.hour_strike_mode.label().to_string();
        move || {
            let mut info =
                egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Hour strike mode");
            info.current_text_value = Some(val.clone());
            info
        }
    });
    combo.response.labelled_by(lbl.id);
    if next != cfg.hour_strike_mode {
        cfg.hour_strike_mode = next;
        res.changed = true;
        res.discrete = true;
    }
    ui.end_row();
}

fn options_and_quiet_window(
    ui: &mut egui::Ui,
    id_salt: &str,
    cfg: &mut PieceAudioConfig,
    is_timer_or_pin: bool,
    res: &mut PieceAudioUiResult,
) {
    ui.add_space(4.0);
    if ui
        .checkbox(
            &mut cfg.visual_pulse_on_chime,
            "Visual chime pulse on surface",
        )
        .on_hover_text("Ripple a subtle warm highlight on this piece whenever its chime strikes.")
        .changed()
    {
        res.changed = true;
        res.discrete = true;
    }
    if ui
        .checkbox(&mut cfg.mute_in_focus, "Mute in Focus / Do Not Disturb")
        .on_hover_text("Silence synced ticks and chimes while Focus mode is active.")
        .changed()
    {
        res.changed = true;
        res.discrete = true;
    }
    if ui
        .checkbox(&mut cfg.quiet_window.enabled, "Quiet hours active window")
        .on_hover_text("Allow ticks and chimes only within the active local-hour window below.")
        .changed()
    {
        res.changed = true;
        res.discrete = true;
    }

    if cfg.quiet_window.enabled {
        egui::Grid::new(("lumap-pa-quiet-grid", id_salt))
            .num_columns(2)
            .spacing(egui::vec2(12.0, 4.0))
            .show(ui, |ui| {
                let lbl = ui.label("Active from hour");
                let r = ui
                    .add(
                        egui::DragValue::new(&mut cfg.quiet_window.start_hour)
                            .range(0..=23)
                            .suffix(":00"),
                    )
                    .labelled_by(lbl.id);
                if r.changed() {
                    res.changed = true;
                }
                if r.drag_stopped() || r.lost_focus() {
                    res.discrete = true;
                }
                ui.end_row();

                let lbl = ui.label("Quiet after hour");
                let r = ui
                    .add(
                        egui::DragValue::new(&mut cfg.quiet_window.end_hour)
                            .range(0..=23)
                            .suffix(":00"),
                    )
                    .labelled_by(lbl.id);
                if r.changed() {
                    res.changed = true;
                }
                if r.drag_stopped() || r.lost_focus() {
                    res.discrete = true;
                }
                ui.end_row();
            });
    }

    if is_timer_or_pin {
        timer_and_pin_cues(ui, cfg, res);
    }
}

fn timer_and_pin_cues(ui: &mut egui::Ui, cfg: &mut PieceAudioConfig, res: &mut PieceAudioUiResult) {
    ui.add_space(4.0);
    ui.label(RichText::new("Timer & memory-pin cues").weak().small());
    if ui
        .checkbox(
            &mut cfg.timer_cues.final_ten_ticks,
            "Final 10 s countdown ticks",
        )
        .changed()
    {
        res.changed = true;
        res.discrete = true;
    }
    if ui
        .checkbox(
            &mut cfg.timer_cues.completion_chime,
            "Work / break completion chime",
        )
        .changed()
    {
        res.changed = true;
        res.discrete = true;
    }
    if ui
        .checkbox(
            &mut cfg.timer_cues.memory_pin_countdown_chime,
            "Memory-pin countdown chime",
        )
        .changed()
    {
        res.changed = true;
        res.discrete = true;
    }
}

fn custom_paths_grid(
    ui: &mut egui::Ui,
    id_salt: &str,
    cfg: &mut PieceAudioConfig,
    res: &mut PieceAudioUiResult,
) {
    ui.add_space(4.0);
    ui.label(
        RichText::new("Custom audio files (.wav / .ogg / .mp3)")
            .weak()
            .small(),
    );
    egui::Grid::new(("lumap-pa-custom-paths", id_salt))
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            path_row(ui, "Custom tick file", &mut cfg.custom_tick_path, res);
            path_row(ui, "Custom tock file", &mut cfg.custom_tock_path, res);
            path_row(ui, "Custom minute file", &mut cfg.custom_minute_path, res);
            path_row(ui, "Custom chime file", &mut cfg.custom_chime_path, res);
        });
}

fn path_row(
    ui: &mut egui::Ui,
    label: &str,
    target: &mut Option<String>,
    res: &mut PieceAudioUiResult,
) {
    let lbl = ui.label(label);
    let mut text = target.clone().unwrap_or_default();
    let te = ui
        .add(egui::TextEdit::singleline(&mut text).hint_text("Optional .wav / .ogg / .mp3"))
        .labelled_by(lbl.id);
    if te.changed() {
        *target = (!text.trim().is_empty()).then_some(text);
        res.changed = true;
    }
    if te.lost_focus() {
        res.discrete = true;
    }
    ui.end_row();
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    #[test]
    fn piece_audio_presets_previews_and_custom_only_fields_work_in_kittest() {
        struct State {
            cfg: PieceAudioConfig,
            previews: Vec<PieceAudioPreview>,
        }

        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(480.0, 720.0))
            .build_ui_state(
                |ui, st: &mut State| {
                    let r = piece_audio_section(ui, "clock-1", &mut st.cfg, true);
                    if let Some(p) = r.preview {
                        st.previews.push(p);
                    }
                },
                State {
                    cfg: PieceAudioConfig::default(),
                    previews: Vec::new(),
                },
            );
        theme::apply(&h.ctx);
        h.run_steps(2);

        // Expand progressive-disclosure section.
        h.get_by_label("Piece audio & chimes").click();
        h.run_steps(2);

        // Custom file pickers hidden on Silent.
        assert!(h.query_by_label("Custom tick file").is_none());

        // Click Soft Quartz preset -> enables audio + shows preview buttons, still hides custom paths.
        h.get_by_label("Soft Quartz (clock-1)").click();
        h.run_steps(2);
        assert!(h.state().cfg.enabled);
        assert_eq!(h.state().cfg.preset, PieceAudioPreset::SoftQuartz);
        assert!(h.query_by_label("Test tick (clock-1)").is_some());
        assert!(h.query_by_label("Test minute (clock-1)").is_some());
        assert!(h.query_by_label("Test chime (clock-1)").is_some());
        assert!(h.query_by_label("Custom tick file").is_none());

        // Preview buttons fire callbacks.
        h.get_by_label("Test tick (clock-1)").click();
        h.get_by_label("Test minute (clock-1)").click();
        h.get_by_label("Test chime (clock-1)").click();
        h.run_steps(2);
        assert_eq!(
            h.state().previews,
            vec![
                PieceAudioPreview::Tick,
                PieceAudioPreview::Minute,
                PieceAudioPreview::Chime
            ]
        );

        // Switching to Custom reveals custom file path fields.
        h.get_by_label("Custom (clock-1)").click();
        h.run_steps(2);
        assert!(h.query_by_label("Custom tick file").is_some());
        assert!(h.query_by_label("Custom tock file").is_some());
        assert!(h.query_by_label("Custom minute file").is_some());
        assert!(h.query_by_label("Custom chime file").is_some());

        // Toggle quiet hours & visual chime pulse.
        h.get_by_label("Quiet hours active window").click();
        h.run_steps(2);
        assert!(h.state().cfg.quiet_window.enabled);
        assert!(h.query_by_label("Active from hour").is_some());
    }
}
