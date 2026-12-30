//! What is on the wall whoever is there: a ribbon of threads that runs across the whole room,
//! and the room's own edges, lit piece by piece. The ribbon drifts by itself, runs through the
//! lamps standing in the room, and takes the swing of a hand that waves: what the hand did
//! runs out along it to both sides. It breaks where the room does, for each piece of wall
//! shows a time of its own.

use super::figures::{line, Canon, Wall};
use super::panes::{Pane, Panes};
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::RoomFields;
use crate::room_fx::fx_kit::{ease_out, light_edges_near};
use crate::room_fx::light_kit::unit;
use crate::room_fx::{Lamps, MAX_LAMPS};
use lumap_core::geom::Vec2;
use std::f64::consts::TAU;

/// The threads of the ribbon.
const THREADS: usize = 7;
/// How bright each is.
const BRIGHT: [f32; THREADS] = [0.35, 0.5, 0.75, 1.0, 0.75, 0.5, 0.35];
/// How much older the ribbon is a frame's width away, in seconds: it drifts so slowly that a
/// second would not show.
const ACROSS: f32 = 6.0;
/// How much more a piece's own age counts for it, for the same reason.
const OWN: f32 = 7.0;
/// How fast each of its waves runs, in radians a second.
const PACE: [f64; 5] = [0.55, 0.41, 0.33, 0.6, 1.4];
/// Seconds from one wave of light over the room's edges to the next.
const ROUND: f64 = 9.0;
/// Seconds between the first thread and the last where they follow a hand.
const TRAIL: f32 = 0.2;
/// How far a lamp draws the ribbon to it, as a share of the frame's width.
const DRAW: f32 = 0.13;
/// How fast a pulse runs over the edges, in frame widths a second, and how long.
const PULSE: f32 = 0.55;
const PULSE_LASTS: f32 = 2.2;
/// The pulses at once.
const PULSES: usize = 4;

/// One lamp, eased in and out so that nothing jumps when it comes or goes.
#[derive(Debug, Clone, Copy, Default)]
struct Glow {
    number: u8,
    at: [f32; 2],
    rgb: [f32; 3],
    on: f32,
    here: bool,
    down: bool,
}

/// Now, running out over the room's edges from one place.
#[derive(Debug, Clone, Copy)]
struct Pulse {
    at: [f32; 2],
    rgb: [f32; 3],
    since: f32,
}

/// A pixel on a real edge.
#[derive(Debug, Clone, Copy)]
struct Seam {
    x: u16,
    y: u16,
    pane: u8,
    /// How much of it is edge.
    share: f32,
}

/// The ribbon and the edges, from one frame to the next.
#[derive(Debug, Clone)]
pub(super) struct Flow {
    width: usize,
    height: usize,
    glows: [Glow; MAX_LAMPS],
    pulses: [Option<Pulse>; PULSES],
    /// How far, in frame widths, each column is from where the ribbon's time begins.
    near: Vec<f32>,
    /// How far through each of its waves the ribbon is, and through the round of the edges.
    phase: [f32; PACE.len()],
    round: f64,
    /// 1 with people there, easing to 0 without.
    company: f32,
    /// Where the threads were in the last column drawn of each piece.
    last: Vec<(usize, [f32; THREADS])>,
    seams: Vec<Seam>,
}

/// The middle of the ribbon somewhere, how far its threads are spread, and its light.
#[derive(Clone, Copy)]
struct Strand {
    middle: [f32; 2],
    spread: f32,
    level: f32,
    ago: f32,
    /// How long ago in the ribbon's own slow time.
    slow: f32,
}

impl Flow {
    pub fn new(fields: &RoomFields, wall: &Panes) -> Self {
        let (w, h) = (fields.width as usize, fields.height as usize);
        let steps = fields.steps_proj.data.len() == w * h;
        let known = fields.edge_dt.data.len().min(w * h);
        let seams = (0..known)
            .filter_map(|i| {
                let step = if steps {
                    fields.steps_proj.data[i]
                } else {
                    0.0
                };
                let share = unit((1.6 - fields.edge_dt.data[i]).max(step));
                (share > 0.0).then(|| Seam {
                    x: (i % w) as u16,
                    y: (i / w) as u16,
                    pane: wall.at(i % w, i / w),
                    share,
                })
            })
            .collect();
        Self {
            width: w,
            height: h,
            glows: [Glow::default(); MAX_LAMPS],
            pulses: [None; PULSES],
            near: vec![0.0; w],
            phase: [0.0; PACE.len()],
            round: 0.0,
            company: 0.0,
            last: vec![(usize::MAX, [0.0; THREADS]); wall.list.len()],
            seams,
        }
    }

    /// The bytes it holds, the same for as long as it lives.
    pub fn capacity(&self) -> usize {
        self.near.capacity() * size_of::<f32>()
            + self.last.capacity() * size_of::<(usize, [f32; THREADS])>()
            + self.seams.capacity() * size_of::<Seam>()
    }

    /// Moves `dt` seconds on, to the lamps that stand there now. A trigger pulled sends a
    /// pulse out from its lamp.
    pub fn step(&mut self, clock: f64, dt: f32, lamps: &Lamps, company: bool) {
        for (phase, pace) in self.phase.iter_mut().zip(PACE) {
            *phase = (clock * pace).rem_euclid(TAU) as f32;
        }
        self.round = (clock / ROUND).rem_euclid(1.0);
        let toward = |tau: f32| 1.0 - (-dt / tau).exp();
        self.company += (f32::from(u8::from(company)) - self.company) * toward(0.6);
        for p in &mut self.pulses {
            if let Some(pulse) = p {
                pulse.since += dt;
            }
            *p = p.filter(|pulse| pulse.since < PULSE_LASTS);
        }
        for g in &mut self.glows {
            g.here = false;
        }
        for lamp in lamps.iter() {
            let known = |g: &Glow| g.on > 0.0 && g.number == lamp.number;
            let free = |g: &Glow| g.on <= 0.0 && !g.here;
            let place = self.glows.iter().position(known);
            let Some(i) = place.or_else(|| self.glows.iter().position(free)) else {
                continue;
            };
            let g = &mut self.glows[i];
            if place.is_none() {
                *g = Glow {
                    number: lamp.number,
                    at: lamp.pos,
                    ..Glow::default()
                };
            }
            let k = toward(0.15);
            for (at, to) in g.at.iter_mut().zip(lamp.pos) {
                *at += (to - *at) * k;
            }
            g.rgb = lamp.rgb.map(unit);
            g.here = true;
            let down = lamp.trigger > 0.6;
            let pulled = down && !g.down;
            g.down = down;
            if pulled {
                let (at, rgb) = (g.at, g.rgb);
                self.pulse(at, rgb);
            }
        }
        for g in &mut self.glows {
            let to = f32::from(u8::from(g.here));
            g.on += (to - g.on) * toward(0.5);
            if g.on < 0.01 {
                // One just lit starts a little above nothing.
                g.on = if g.here { 0.01 } else { 0.0 };
            }
        }
        self.measure();
    }

    /// Sends now out over the edges from `at`.
    pub fn pulse(&mut self, at: [f32; 2], rgb: [f32; 3]) {
        let oldest = |p: &Option<Pulse>| p.map_or(f32::INFINITY, |p| p.since);
        let place = self
            .pulses
            .iter_mut()
            .max_by(|a, b| oldest(a).total_cmp(&oldest(b)));
        if let Some(place) = place {
            *place = Some(Pulse {
                at,
                rgb,
                since: 0.0,
            });
        }
    }

    /// Where the ribbon's time begins: at the nearest lamp, in the middle with none.
    fn measure(&mut self) {
        let wide = self.width.max(1) as f32;
        let any = self.glows.iter().map(|g| g.on).fold(0.0, f32::max);
        for (x, near) in self.near.iter_mut().enumerate() {
            let x = (x as f32 + 0.5) / wide;
            *near = self
                .glows
                .iter()
                .filter(|g| g.on > 0.0)
                .map(|g| (x - g.at[0] / wide).abs() + 1.0 - g.on)
                .fold((x - 0.5).abs() + any, f32::min);
        }
    }

    /// How long ago the ribbon and the edges are at column `x` of `pane`, in their slow time.
    fn ago(&self, wall: &Wall<'_>, pane: &Pane, x: usize) -> f32 {
        let at = |x: usize| self.near.get(x).copied().unwrap_or_default();
        let whole = at((pane.at[0] as usize).min(self.width.saturating_sub(1)));
        let across = pane.flat * whole + (1.0 - pane.flat) * at(x);
        wall.apart * (ACROSS * across + OWN * pane.own)
    }

    /// Draws the ribbon.
    pub fn ribbon(&mut self, out: &mut Rgba, wall: &Wall<'_>, canons: &[Option<Canon>]) {
        for last in &mut self.last {
            last.0 = usize::MAX;
        }
        for x in 0..self.width {
            for run in wall.panes.runs(x) {
                let pane = usize::from(run.pane);
                let strand = self.strand(wall, &wall.panes.list[pane], x, canons);
                let (from, to) = (f32::from(run.from), f32::from(run.to));
                let reach = strand.spread * 3.6 + 16.0 * wall.fine;
                let high = strand.middle[0].min(strand.middle[1]) - reach;
                let low = strand.middle[0].max(strand.middle[1]) + reach;
                if low < from || high > to || strand.level <= 0.0 {
                    continue;
                }
                self.threads(out, wall, (x, run.from, run.to, pane), &strand, canons);
            }
        }
    }

    /// Where the ribbon is at column `x` of `pane`, and how bright.
    fn strand(&self, wall: &Wall<'_>, pane: &Pane, x: usize, canons: &[Option<Canon>]) -> Strand {
        let (wide, tall) = (self.width as f32, self.height as f32);
        let px = x as f32 + 0.5;
        let u = px / wide * std::f32::consts::TAU;
        let slow = self.ago(wall, pane, x);
        let p = &self.phase;
        let swing = (u * 0.9 - p[0] + slow * 0.55).sin();
        let ripple = (u * 2.1 + p[1] - slow * 0.41 + 1.0).sin();
        let fan = 0.5 + 0.5 * (u * 1.3 + p[2] - slow * 0.33).sin();
        let idle = tall * (0.47 + 0.15 * swing + 0.06 * ripple);
        let mut out = Strand {
            middle: [idle; 2],
            spread: tall * (0.0075 + 0.031 * fan * fan.sqrt()),
            level: 1.0,
            ago: slow * 0.37,
            slow,
        };
        let (mut hand, mut stir, mut ago, mut sum) = ([0.0; 2], 0.0, 0.0, 0.0);
        for canon in canons.iter().flatten() {
            let weight = (-3.0 * ((px - canon.x) / canon.space).abs()).exp() + 1e-6;
            let old = wall.apart * canon.ago_at(pane, px);
            for (h, trail) in hand.iter_mut().zip([0.0, TRAIL]) {
                let then = wall.past.when(wall.past.lag() + old + trail);
                let stand = wall.past.stand(then, canon.who);
                *h += weight * stand.hand;
                stir += weight * stand.stir * 0.5;
            }
            ago += weight * old;
            sum += weight;
        }
        if sum > 0.0 {
            let swung = ease_out(stir / sum) * self.company;
            for (m, h) in out.middle.iter_mut().zip(hand) {
                *m += (h / sum - *m) * swung;
            }
            out.spread *= 1.0 - 0.55 * swung;
            out.level = 1.0 - self.company * 0.78 * (1.0 - swung);
            out.ago += (ago / sum - out.ago) * self.company;
        }
        let (mut drawn, mut height) = (0.0, 0.0);
        for g in self.glows.iter().filter(|g| g.on > 0.0) {
            let k = self.pull(g, px);
            drawn += k;
            height += k * g.at[1];
        }
        if drawn > 1e-4 {
            let k = drawn.min(1.0);
            for m in &mut out.middle {
                *m += (height / drawn - *m) * k;
            }
            out.spread *= 1.0 - 0.9 * k;
        }
        out
    }

    /// How much of the ribbon's way at `x` the lamp `g` decides, 0 to 1.
    fn pull(&self, g: &Glow, x: f32) -> f32 {
        let d = (x - g.at[0]) / (DRAW * self.width as f32);
        g.on * (-d * d).exp()
    }

    /// The ribbon's colour at column `x`: that of the time it shows, and a lamp's near it.
    fn tone(&self, wall: &Wall<'_>, x: f32, ago: f32, canons: &[Option<Canon>]) -> [f32; 3] {
        let mut tone = wall.tones.at(0, ago);
        let near = canons.iter().flatten().min_by(|a, b| {
            let far = |c: &Canon| ((x - c.x) / c.space).abs();
            far(a).total_cmp(&far(b))
        });
        if let Some(canon) = near {
            let own = wall.tones.at(canon.who, ago);
            tone = std::array::from_fn(|i| tone[i] + (own[i] - tone[i]) * self.company);
        }
        for g in self.glows.iter().filter(|g| g.on > 0.0) {
            let k = 0.85 * self.pull(g, x);
            tone = std::array::from_fn(|i| tone[i] + (g.rgb[i] - tone[i]) * k);
        }
        tone
    }

    /// Draws the threads of `strand` in one run `(column, first row, last row, piece)`.
    fn threads(
        &mut self,
        out: &mut Rgba,
        wall: &Wall<'_>,
        (x, from, to, pane): (usize, u16, u16, usize),
        strand: &Strand,
        canons: &[Option<Canon>],
    ) {
        let u = (x as f32 + 0.5) / self.width as f32 * std::f32::consts::TAU;
        let (before, mut ys) = self.last[pane];
        let level = strand.level * wall.strength * wall.lift(strand.ago);
        for (j, y) in ys.iter_mut().enumerate() {
            let side = j as f32 - (THREADS / 2) as f32;
            let own = (u * 1.7 - self.phase[3] + strand.slow * 0.6 + j as f32 * 1.3).sin();
            let along = j as f32 / (THREADS - 1) as f32;
            let middle = strand.middle[0] + (strand.middle[1] - strand.middle[0]) * along;
            let now = middle + side * strand.spread * (0.8 + 0.3 * own);
            let steep = if before != usize::MAX && before + 1 == x {
                (now - *y).abs().min(6.0)
            } else {
                0.0
            };
            *y = now;
            let slant = (1.0 + steep * steep).sqrt();
            let half = 2.4 * wall.fine * slant;
            let shimmer = (u * 3.0 - self.phase[4] + strand.slow * 1.4 + j as f32 * 0.9).sin();
            let bright = BRIGHT[j] * (0.55 + 0.45 * shimmer) * level;
            let top = (now - half).max(f32::from(from));
            let low = (now + half).min(f32::from(to));
            if bright <= 0.0 || top >= low {
                continue;
            }
            let ago = strand.ago + 0.12 * side.abs();
            let tone = self.tone(wall, x as f32 + 0.5, ago, canons);
            for row in top as usize..(low.ceil() as usize).min(usize::from(to)) {
                let d = (row as f32 + 0.5 - now) / (slant * wall.fine);
                let k = line(d);
                if k > 0.0 {
                    let lit = light::tint(tone, k * bright, 0.35 * k);
                    light::add(out, x as i64, row as i64, lit);
                }
            }
        }
        self.last[pane] = (x, ys);
    }

    /// Lights the room's edges: a slow wave that goes from piece to piece, `swell` over all of
    /// them, the pulses, and the lamps where they stand.
    pub fn edges(&self, out: &mut Rgba, wall: &Wall<'_>, swell: f32) {
        let level = (1.0 - 0.5 * self.company) * wall.strength;
        let mut panes = [([0.0; 3], 0.0); 256];
        for (lit, pane) in panes.iter_mut().zip(&wall.panes.list) {
            let ago = self.ago(wall, pane, pane.at[0] as usize);
            let at = (self.round - f64::from(ago) / ROUND).rem_euclid(1.0) as f32 - 0.12;
            let crest = (1.0 - (at / 0.09) * (at / 0.09)).max(0.0);
            let after = if at > 0.0 {
                0.35 * (-at / 0.12).exp()
            } else {
                0.0
            };
            let glow = 0.1 + 0.55 * crest * crest + after;
            *lit = (
                wall.tones.at(0, ago * 0.37),
                glow * level + swell * wall.strength,
            );
        }
        let pulsing = self.pulses.iter().any(Option::is_some);
        for seam in &self.seams {
            let (tone, glow) = panes[usize::from(seam.pane)];
            let (x, y) = (i64::from(seam.x), i64::from(seam.y));
            light::add(out, x, y, light::tint(tone, glow * seam.share, 0.0));
            if pulsing {
                self.pulse_on(out, wall, seam);
            }
        }
        for g in self.glows.iter().filter(|g| g.on > 0.0) {
            self.lamp(out, wall, g);
        }
    }

    /// The light the pulses put on one pixel of an edge.
    fn pulse_on(&self, out: &mut Rgba, wall: &Wall<'_>, seam: &Seam) {
        let wide = self.width as f32;
        for p in self.pulses.iter().flatten() {
            let (dx, dy) = (f32::from(seam.x) - p.at[0], f32::from(seam.y) - p.at[1]);
            // Behind the crest it dies away; before it there is nothing yet.
            let behind = p.since * PULSE - dx.hypot(dy) / wide;
            if !(0.0..0.3).contains(&behind) {
                continue;
            }
            let rise = (behind / 0.012).min(1.0);
            let left = 1.0 - p.since / PULSE_LASTS;
            let k = rise * (-behind / 0.07).exp() * left * seam.share * wall.strength;
            let lit = light::tint(p.rgb, k, 0.3 * k);
            light::add(out, i64::from(seam.x), i64::from(seam.y), lit);
        }
    }

    /// A lamp's own light: on the edges round it, and a small ring where it stands.
    fn lamp(&self, out: &mut Rgba, wall: &Wall<'_>, g: &Glow) {
        let wide = self.width as f32;
        let [r, green, b] = g.rgb;
        let alpha = g.on * wall.strength;
        let colour = [r, green, b, alpha];
        light_edges_near(
            out,
            &crate::room_fx::fx_kit::RoomEdges::new(wall.fields),
            g.at,
            colour,
            wide * 0.2,
            wide * 0.07,
        );
        let at = Vec2::new(f64::from(g.at[0]), f64::from(g.at[1]));
        let fine = f64::from(wall.fine);
        light::radial_add(out, at, 22.0 * fine, |d, _| {
            let d = (d / fine) as f32;
            let core = (1.0 - d / 14.0).max(0.0);
            light::tint(
                g.rgb,
                alpha * (0.5 * core * core + 0.45 * line(d - 17.0)),
                0.4 * core,
            )
        });
    }
}
