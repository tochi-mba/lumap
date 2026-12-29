//! The System HUD: the last thirty readings of four loads, drawn as concentric arc gauges and
//! sparklines. The readings come from [`crate::live_input::telemetry`]; the frame rate is the
//! widget's own count of how often it is asked for a frame.

use super::ctx::{Ctx, GAP, LEAST, SECOND, SMALL};
use super::layout::{Area, Arrangement};
use super::motion::mark_of;
use crate::live_input::telemetry::Reading;
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI};

/// Seconds a changed gauge ring fades smoothly on the wall without a jump.
const WALL_FADE: f64 = 1.0;

/// Readings kept for each sparkline.
pub const SAMPLES: usize = 30;
/// The frame rate a full FPS gauge stands for.
const FULL_FPS: f32 = 60.0;

/// One gauge: its name, its latest value as a share `0..=1`, the words for it and its history.
#[derive(Debug, Clone, PartialEq)]
pub struct Gauge {
    /// `CPU`, `MEM`, `GPU`, `FPS`, `DISK` or `TEMP`.
    pub name: &'static str,
    /// The latest value as a share of full.
    pub share: Option<f32>,
    /// The latest value in words (`42%`, `60 fps`, `51 C`).
    pub words: String,
    /// Recent shares, oldest first.
    pub history: Vec<f32>,
}

/// The readings a HUD has seen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HudHistory {
    readings: VecDeque<(Reading, Option<f32>)>,
}

impl HudHistory {
    /// Adds a reading, with the frame rate measured at the time.
    pub fn push(&mut self, reading: Reading, fps: Option<f32>) {
        if self.readings.len() == SAMPLES {
            self.readings.pop_front();
        }
        self.readings.push_back((reading, fps));
    }

    /// How many readings it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.readings.len()
    }

    /// True before the first reading.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.readings.is_empty()
    }

    /// True when readings came but none said anything, not even the frame rate (a system
    /// lumap cannot read).
    #[must_use]
    pub fn silent(&self) -> bool {
        self.readings
            .iter()
            .all(|(r, fps)| r.is_empty() && fps.is_none())
    }

    /// A history made of the same reading `n` times (previews and tests).
    #[must_use]
    pub fn steady(reading: Reading, fps: Option<f32>, n: usize) -> Self {
        let mut h = Self::default();
        for _ in 0..n {
            h.push(reading, fps);
        }
        h
    }

    fn gauge(
        &self,
        name: &'static str,
        pick: impl Fn(&(Reading, Option<f32>)) -> Option<f32>,
        full: f32,
        unit: &str,
    ) -> Gauge {
        let history: Vec<f32> = self
            .readings
            .iter()
            .filter_map(&pick)
            .map(|v| (v / full).clamp(0.0, 1.0))
            .collect();
        let latest = self.readings.back().and_then(&pick);
        Gauge {
            name,
            share: latest.map(|v| (v / full).clamp(0.0, 1.0)),
            words: latest.map_or_else(|| "--".to_string(), |v| format!("{v:.0}{unit}")),
            history,
        }
    }

    /// The four gauges: CPU, memory, graphics (the frame rate where the graphics load is not
    /// known) and disk (the temperature where the disk is not known).
    #[must_use]
    pub fn gauges(&self) -> [Gauge; 4] {
        let has =
            |f: fn(&Reading) -> Option<f32>| self.readings.iter().any(|(r, _)| f(r).is_some());
        let third = if has(|r| r.gpu) {
            self.gauge("GPU", |(r, _)| r.gpu, 100.0, "%")
        } else {
            self.gauge("FPS", |(_, fps)| *fps, FULL_FPS, " fps")
        };
        let fourth = if !has(|r| r.disk) && has(|r| r.thermal_c) {
            self.gauge("TEMP", |(r, _)| r.thermal_c, 100.0, " C")
        } else {
            self.gauge("DISK", |(r, _)| r.disk, 100.0, "%")
        };
        [
            self.gauge("CPU", |(r, _)| r.cpu, 100.0, "%"),
            self.gauge("MEM", |(r, _)| r.memory, 100.0, "%"),
            third,
            fourth,
        ]
    }
}

/// Four rings of three-quarter arcs, and for each its name, its value and a sparkline of the last
/// minute. With no reading, the empty rings alone.
pub(crate) fn system_hud(c: &mut Ctx<'_, '_>) {
    let live = c.live;
    let none = HudHistory::default();
    let hud = live.hud.as_ref().unwrap_or(&none);
    let gauges = hud.gauges();
    let at = c.parts();
    let blank = hud.is_empty() || hud.silent();
    let place = if blank { c.body().square() } else { at.graphic };
    let (gx, gy) = place.at(0.5, 0.5);
    let s = c.look.stroke;
    let outer = place.w * 0.46;
    let band = outer / 4.8;
    let from = FRAC_PI_2 + PI / 4.0;
    let sweep = PI * 1.5;
    for (i, g) in gauges.iter().enumerate() {
        let r = outer - band * i as f32;
        let width = (band * 0.5).max(2.0) * s.min(1.5);
        c.canvas
            .arc(gx, gy, r, width, from, sweep, c.soft_ink(0.16));
        let share = c.motion.eased(
            mark_of(&(2, ("gauge", i))),
            g.share.unwrap_or(0.0),
            WALL_FADE,
        );
        if g.share.is_some() {
            let alpha = 0.95 - 0.15 * i as f32;
            let ink = c.accent_ink(alpha).glow(0.3, 6.0);
            c.canvas
                .arc(gx, gy, r, width, from, sweep * share.max(0.01), ink);
        }
    }
    if blank {
        return;
    }
    let rows = Area {
        w: at.second.x + at.second.w - at.main.x,
        h: at.second.y + at.second.h - at.main.y,
        ..at.main
    };
    let cells = if c.arrangement() == Arrangement::Strip {
        rows.cells(4, 1.6, GAP)
    } else {
        rows.cells_down(4, 5.0)
    };
    for ((i, g), cell) in gauges.iter().enumerate().zip(cells) {
        gauge_row(c, i, g, cell);
    }
}

/// One gauge in words: its name on the left, its value on the right, its last minute under
/// them where there is room.
fn gauge_row(c: &mut Ctx<'_, '_>, i: usize, g: &Gauge, cell: Area) {
    let drawn = c.look.fine && g.history.len() >= 2 && cell.h > SECOND * 1.2;
    let (top, line) = cell.split_down(if drawn { 0.62 } else { 1.0 }, 2.0);
    let (name, value) = top.split_across(0.42, 4.0);
    let ink = c.accent_ink(0.95);
    c.line(
        g.name,
        name.at(0.0, 0.5),
        SMALL.max(LEAST),
        name.w,
        0.0,
        ink,
    );
    let ink = c.text_ink(0.96);
    c.value(("value", i), &g.words, value, SECOND * 1.3, 1.0, ink);
    if !drawn {
        return;
    }
    let step = line.w / (SAMPLES - 1) as f32;
    let start = line.x + line.w - step * (g.history.len() - 1) as f32;
    let pts: Vec<(f32, f32)> = g
        .history
        .iter()
        .enumerate()
        .map(|(k, v)| (start + step * k as f32, line.y + line.h * (1.0 - v)))
        .collect();
    let (wide, ink) = (c.stroke(1.8), c.soft_ink(0.75));
    for p in pts.windows(2) {
        c.canvas.line(p[0], p[1], wide, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(cpu: f32) -> Reading {
        Reading {
            cpu: Some(cpu),
            memory: Some(50.0),
            gpu: None,
            disk: None,
            thermal_c: Some(55.0),
        }
    }

    #[test]
    fn the_history_keeps_thirty_readings_and_names_its_gauges() {
        let mut h = HudHistory::default();
        assert!(h.is_empty() && h.silent());
        for i in 0..40 {
            h.push(reading(i as f32), Some(30.0));
        }
        assert_eq!(h.len(), SAMPLES);
        let [cpu, mem, third, fourth] = h.gauges();
        assert_eq!(cpu.name, "CPU");
        assert_eq!(cpu.words, "39%");
        assert!((cpu.share.unwrap_or(0.0) - 0.39).abs() < 1e-6);
        assert!(
            (cpu.history[0] - 0.10).abs() < 1e-6,
            "the oldest kept is the 11th"
        );
        assert_eq!(mem.words, "50%");
        // No graphics load: the frame rate; no disk: the temperature.
        assert_eq!((third.name, third.words.as_str()), ("FPS", "30 fps"));
        assert!((third.share.unwrap_or(0.0) - 0.5).abs() < 1e-6);
        assert_eq!((fourth.name, fourth.words.as_str()), ("TEMP", "55 C"));
        assert!(!h.silent());
    }

    #[test]
    fn graphics_and_disk_are_shown_when_known_and_blanks_read_as_dashes() {
        let r = Reading {
            gpu: Some(70.0),
            disk: Some(5.0),
            ..Reading::default()
        };
        let h = HudHistory::steady(r, None, 3);
        let [cpu, _, gpu, disk] = h.gauges();
        assert_eq!((cpu.words.as_str(), cpu.share), ("--", None));
        assert!(cpu.history.is_empty());
        assert_eq!((gpu.name, gpu.words.as_str()), ("GPU", "70%"));
        assert_eq!((disk.name, disk.words.as_str()), ("DISK", "5%"));
        assert!(HudHistory::steady(Reading::default(), None, 2).silent());
    }

    #[test]
    fn empty_system_hud_draws_no_text_and_no_filled_panel() {
        use super::super::{compose, render_widget_frame, Around, WidgetLive, WidgetTime};
        use lumap_core::project::{WidgetConfig, WidgetKind};
        let cfg = WidgetConfig::preset(WidgetKind::SystemHud);
        let font = crate::banner::font();
        let time = WidgetTime::sample();
        let with_font = render_widget_frame(&cfg, 448, 288, &time, None, font.as_ref());
        let shapes_only = render_widget_frame(&cfg, 448, 288, &time, None, None);
        assert_eq!(
            with_font.rgba, shapes_only.rgba,
            "empty SystemHud must not invent text or fake readings"
        );
        let mid_alpha = shapes_only.rgba[((144 * 448 + 224) * 4 + 3) as usize];
        assert_eq!(mid_alpha, 0, "interior of SystemHud rings must stay dark");

        let live = WidgetLive {
            hud: Some(HudHistory::steady(reading(42.0), Some(60.0), 4)),
            ..WidgetLive::default()
        };
        let around = Around {
            time: &time,
            light: None,
            font: font.as_ref(),
            live: &live,
        };
        let mut motion = super::super::motion::Motion::default();
        let scene = compose(&cfg, (448, 288), &around, &mut motion);
        let floor = 448_u32.min(288) as f32 * 0.06 - 0.05;
        for (text, size) in scene.text_sizes() {
            assert!(
                size >= floor,
                "SystemHud drew {text:?} at {size:.2}px < {floor:.2}px"
            );
        }
    }

    #[test]
    fn system_hud_arc_change_fades_over_one_second_and_then_rests() {
        use super::super::{compose, peak_of, stage::Stage, Around, WidgetLive, WidgetTime};
        use lumap_core::project::{WidgetConfig, WidgetKind};
        use std::sync::Arc;
        let cfg = WidgetConfig::preset(WidgetKind::SystemHud);
        let font = crate::banner::font();
        let mut stage = Stage::default();
        let mut motion = super::super::motion::Motion::default();
        let frame_at = |elapsed: f64,
                        cpu: f32,
                        stage: &mut Stage,
                        motion: &mut super::super::motion::Motion| {
            let time = WidgetTime {
                elapsed,
                ..WidgetTime::sample()
            };
            let live = WidgetLive {
                hud: Some(HudHistory::steady(reading(cpu), Some(60.0), 4)),
                ..WidgetLive::default()
            };
            let around = Around {
                time: &time,
                light: None,
                font: font.as_ref(),
                live: &live,
            };
            let scene = compose(&cfg, (448, 288), &around, motion);
            stage.paint(scene, (448, 288), font.as_ref(), peak_of(&cfg), (0, 0))
        };
        let initial = frame_at(1.0, 20.0, &mut stage, &mut motion);
        let still = frame_at(1.8, 20.0, &mut stage, &mut motion);
        assert!(Arc::ptr_eq(&initial, &still), "idle HUD reuses frame");

        let start = frame_at(2.0, 85.0, &mut stage, &mut motion);
        let late = frame_at(2.7, 85.0, &mut stage, &mut motion);
        let settled = frame_at(3.2, 85.0, &mut stage, &mut motion);
        let rested = frame_at(5.0, 85.0, &mut stage, &mut motion);
        assert!(!Arc::ptr_eq(&start, &late), "still fading at 0.7 s");
        assert!(!Arc::ptr_eq(&late, &settled), "completes fade after 1.0 s");
        assert!(Arc::ptr_eq(&settled, &rested), "rests after 1.0 s fade");
    }
}
