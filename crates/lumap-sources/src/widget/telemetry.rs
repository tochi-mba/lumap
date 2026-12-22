//! The System HUD: the last thirty readings of four loads, drawn as concentric arc gauges and
//! sparklines. The readings come from [`crate::live_input::telemetry`]; the frame rate is the
//! widget's own count of how often it is asked for a frame.

use super::draw::Ctx;
use crate::live_input::telemetry::Reading;
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI};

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

/// Where a gauge's arc starts, and how far round it goes.
const ARC_FROM: f32 = FRAC_PI_2 + PI / 4.0;
const ARC_SWEEP: f32 = PI * 1.5;

/// The radius and the thickness of gauge `i`'s ring in a graphic `side` across.
fn ring(side: f32, i: usize, stroke: f32) -> (f32, f32) {
    let outer = side * 0.46;
    let band = outer / 5.2;
    (
        outer - band * i as f32,
        (band * 0.42).max(2.0) * stroke.min(1.5),
    )
}

/// The HUD's still part: the four rings' tracks.
pub(crate) fn system_hud_still(c: &mut Ctx<'_, '_>) {
    let (gx, gy, side) = c.graphic();
    for i in 0..4 {
        let (r, width) = ring(side, i, c.look.stroke);
        c.canvas
            .arc(gx, gy, r, width, ARC_FROM, ARC_SWEEP, c.soft_ink(0.16));
    }
}

/// Four rings of three-quarter arcs on the left, a row each on the right: name, value and a
/// sparkline of the last minute.
pub(crate) fn system_hud(c: &mut Ctx<'_, '_>) {
    let live = c.live;
    let none = HudHistory::default();
    let hud = live.hud.as_ref().unwrap_or(&none);
    let gauges = hud.gauges();
    let (gx, gy, side) = c.graphic();
    let s = c.look.stroke;
    for (i, g) in gauges.iter().enumerate() {
        let (r, width) = ring(side, i, s);
        if let Some(v) = g.share {
            let alpha = 0.95 - 0.15 * i as f32;
            c.canvas.arc(
                gx,
                gy,
                r,
                width,
                ARC_FROM,
                ARC_SWEEP * v.max(0.01),
                c.accent_ink(alpha).glow(0.3, 5.0),
            );
        }
    }
    let col = c.column();
    let (x, w) = (col.x, col.w);
    if hud.is_empty() || hud.silent() {
        let size = (col.h * 0.1).clamp(9.0, 20.0);
        let note = if hud.is_empty() {
            "Reading this computer..."
        } else {
            "This system gives no readings yet"
        };
        let area = (x, col.top, w, col.h);
        c.block(note, area, (size, 8.0), c.soft_ink(0.85));
        return;
    }
    let row = col.h / 4.0;
    let size = (row * 0.34).clamp(8.0, 20.0);
    for (i, g) in gauges.iter().enumerate() {
        let top = col.top + row * i as f32;
        let mid = top + row * 0.3;
        let name_w = w * 0.3;
        c.line(g.name, (x, mid), size, name_w, 0.0, c.accent_ink(0.85));
        c.line(
            &g.words,
            (x + w, mid),
            size,
            w * 0.45,
            1.0,
            c.text_ink(0.95),
        );
        if !c.look.fine || g.history.len() < 2 {
            continue;
        }
        let (y0, y1) = (top + row * 0.62, top + row * 0.92);
        let step = w / (SAMPLES - 1) as f32;
        let start = x + w - step * (g.history.len() - 1) as f32;
        let pts: Vec<(f32, f32)> = g
            .history
            .iter()
            .enumerate()
            .map(|(k, v)| (start + step * k as f32, y1 - (y1 - y0) * v))
            .collect();
        for p in pts.windows(2) {
            c.canvas.line(p[0], p[1], 1.2 * s, c.soft_ink(0.75));
        }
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
}
