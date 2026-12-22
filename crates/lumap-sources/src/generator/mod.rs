//! Procedural animated sources, rendered on the CPU so the oracle can test them.

mod architectural;
mod big_days;
mod canvas;
mod door;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod flash_tests;
mod hearth;
mod helpers;
mod illusions;
mod lattice;
mod looks;
mod nature;
mod scenes;
mod scenes_odyssey;
mod scratch;
mod seasonal;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod wall_tests;
mod window;

use crate::phase::Phase;
use crate::song_lock::SongLock;
use crate::{AudioPulse, Frame, FrameSource, ShowHour, SongPlace};
pub(crate) use canvas::cover;
use canvas::Canvas;
use lattice::Lattice;
use lumap_core::project::{GeneratorKind, Playback, SourceKind, STROBE_FLASHES_PER_SECOND};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Side length of a generated frame that is square.
pub const GENERATOR_SIZE: u32 = 256;

#[inline]
fn tint_px(v: f64, color: [f32; 4]) -> [u8; 4] {
    let v = v.clamp(0.0, 1.0);
    [
        (v * f64::from(color[0].clamp(0.0, 1.0)) * 255.0).round() as u8,
        (v * f64::from(color[1].clamp(0.0, 1.0)) * 255.0).round() as u8,
        (v * f64::from(color[2].clamp(0.0, 1.0)) * 255.0).round() as u8,
        (f64::from(color[3].clamp(0.0, 1.0)) * 255.0).round() as u8,
    ]
}

/// The size a generator draws at when nothing says where it is shown: square, or for a scene
/// painted from a tall photograph, that photograph's own shape (9:16, 2:3 or 3:4), so a door
/// or a panel gets the picture as it was made, at more of its own resolution.
pub fn native_size(kind: GeneratorKind) -> (u32, u32) {
    match kind {
        GeneratorKind::AbyssalHallway
        | GeneratorKind::NeonSubway
        | GeneratorKind::NocturnalAlley
        | GeneratorKind::OrbitalAirlock
        | GeneratorKind::PaperForest
        | GeneratorKind::StainedGlassWaltz
        | GeneratorKind::UkiyoeStorm => (256, 456),
        // The corridor is cut narrower than its photograph, to the walls.
        GeneratorKind::CathedralCorridor => (224, 456),
        GeneratorKind::KyotoWindow => (256, 384),
        GeneratorKind::AstrolabeVault
        | GeneratorKind::EscherStairwell
        | GeneratorKind::GhibliWorkshop
        | GeneratorKind::MonolithRift
        | GeneratorKind::StopmotionVillage => (288, 384),
        _ => (GENERATOR_SIZE, GENERATOR_SIZE),
    }
}

/// The size a generator draws at for a place `aspect` times as wide as it is tall (`None`
/// when that is not known). A tall photograph keeps its own shape whatever shows it. Every
/// other kind takes the shape of the place, for about as many pixels as its square picture
/// has, and draws what must stay round (a dish, a moon, a heart) round in it.
pub fn size_for(kind: GeneratorKind, aspect: Option<f64>) -> (u32, u32) {
    let native = native_size(kind);
    match aspect {
        Some(aspect) if big_days::draws(kind) => big_days::size_for(aspect),
        Some(aspect) if native == (GENERATOR_SIZE, GENERATOR_SIZE) => {
            crate::size_at_aspect(aspect, GENERATOR_SIZE)
        }
        _ => native,
    }
}

/// Renders a pattern at time `t` (seconds, already scaled by speed) tinted with `color`, as a
/// square picture `size` pixels a side.
pub fn render(kind: GeneratorKind, t: f64, color: [f32; 4], size: u32) -> Frame {
    render_sized(kind, t, color, size, size)
}

/// Renders a pattern at time `t` (seconds, already scaled by speed) tinted with `color`, as a
/// picture `width` by `height` pixels: what fills a surface (bricks, a photograph) fills the
/// picture, and what must keep its shape (a circle, a heart) keeps it.
pub fn render_sized(
    kind: GeneratorKind,
    t: f64,
    color: [f32; 4],
    width: u32,
    height: u32,
) -> Frame {
    let c = Canvas::new(width, height);
    if let Some(frame) = moving(kind, t, c, color, AudioPulse::QUIET) {
        return frame;
    }
    if let Some(frame) = looks::render(kind, t, c, color) {
        return frame;
    }
    match kind {
        GeneratorKind::Plasma => c.shade(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let s = (u * 8.0 + t).sin()
                + (v * 6.0 - t * 1.3).sin()
                + ((u + v) * 5.0 + t * 0.7).sin()
                + ((u * u + v * v).sqrt() * 9.0 - t * 2.0).sin();
            s.mul_add(0.125, 0.5)
        }),
        GeneratorKind::Noise => c.shade(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            value_noise(u * 6.0, v * 6.0, t * 0.8)
        }),
        GeneratorKind::ColorCycle => c.paint(color, move |x, y| {
            let (u, _) = c.uv(x, y);
            hsv_to_rgb((u + t * 0.1).rem_euclid(1.0), 1.0, 1.0)
        }),
        GeneratorKind::Strobe => {
            let on = (t * f64::from(STROBE_FLASHES_PER_SECOND)).rem_euclid(1.0) < 0.5;
            Frame::solid(2, 2, tint_px(if on { 1.0 } else { 0.0 }, color))
        }
        GeneratorKind::Radar => {
            let sweep = (t * 1.5).rem_euclid(TAU);
            // A range ring every tenth of the dish, never thinner than the pixels can show.
            let ring_half = 0.004_f64.max(0.75 * c.px);
            c.shade(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (dx, dy) = c.sq(u, v);
                let r = dx.hypot(dy);
                let dish = cover(0.5 - r, c.px);
                if dish <= 0.0 {
                    return 0.0;
                }
                let angle = dy.atan2(dx).rem_euclid(TAU);
                let behind = (sweep - angle).rem_euclid(TAU) / TAU;
                // The beam's leading edge, a pixel wide along its arc instead of a staircase.
                let ahead = TAU * (1.0 - behind) * r;
                let lead = (1.0 - ahead / c.px).clamp(0.0, 1.0);
                let from_ring = ((r * 10.0 + 0.5).rem_euclid(1.0) - 0.5).abs() / 10.0;
                let ring = 0.25 * cover(ring_half - from_ring, c.px);
                (((1.0 - behind).powi(3) + lead) * 0.9 + ring) * dish
            })
        }
        GeneratorKind::GridPulse => {
            let pulse = (t * 2.0).sin().mul_add(0.5, 0.5);
            c.shade(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                // Lines two pixels wide on every eighth of the picture; black between them.
                let near = |p: f64| ((p * 8.0 + 0.5).rem_euclid(1.0) - 0.5).abs() / 8.0;
                let line = cover(c.du - near(u), c.du).max(cover(c.dv - near(v), c.dv));
                (0.6 + 0.4 * pulse) * line
            })
        }
        // Drawn by `looks::render` above.
        _ => Frame::solid(2, 2, tint_px(0.0, color)),
    }
}

/// Renders the generators that answer the music themselves (the architectural, hearth and
/// seasonal looks), or `None` for any other kind.
fn moving(
    kind: GeneratorKind,
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
) -> Option<Frame> {
    architectural::render(kind, t, c, color, pulse)
        .or_else(|| hearth::render(kind, t, c, color, pulse))
        .or_else(|| seasonal::render(kind, t, c, color, pulse))
        .or_else(|| big_days::render(kind, t, c, color, pulse, big_days::Told::default()))
}

/// Renders a pattern as [`render_sized`] does, moving with the music as `pulse` says. Given
/// [`AudioPulse::QUIET`] it is exactly [`render_sized`]. A look with a beat response of its
/// own (the laser's fan of rays, the embers' sparks) answers in its own way; every other look
/// breathes with the song through [`AudioPulse::pump`]. The pulse is an input, like `t`: the
/// same pulse draws the same picture.
pub fn render_live(
    kind: GeneratorKind,
    t: f64,
    color: [f32; 4],
    width: u32,
    height: u32,
    pulse: AudioPulse,
) -> Frame {
    let pulse = pulse.clamped();
    if pulse.is_quiet() {
        return render_sized(kind, t, color, width, height);
    }
    if let Some(frame) = moving(kind, t, Canvas::new(width, height), color, pulse) {
        return frame;
    }
    let gain = pulse.pump();
    let dimmed = [color[0] * gain, color[1] * gain, color[2] * gain, color[3]];
    render_sized(kind, t, dimmed, width, height)
}

fn hsv_to_rgb(h: f64, s: f64, v: f64) -> [f64; 3] {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match (i as i64).rem_euclid(6) {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

fn hash(x: i64, y: i64, z: i64) -> f64 {
    let mut h = (x.wrapping_mul(374_761_393)
        ^ y.wrapping_mul(668_265_263)
        ^ z.wrapping_mul(2_147_483_647)) as u64;
    h ^= h >> 13;
    h = h.wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h % 10_000) as f64 / 10_000.0
}

fn value_noise(x: f64, y: f64, z: f64) -> f64 {
    noise_with(x, y, z, hash)
}

/// Value noise at a point, its lattice corners from `corner`.
fn noise_with(x: f64, y: f64, z: f64, corner: impl Fn(i64, i64, i64) -> f64) -> f64 {
    let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
    let (fx, fy, fz) = (x - xi, y - yi, z - zi);
    let smooth = |t: f64| t * t * (3.0 - 2.0 * t);
    let (sx, sy, sz) = (smooth(fx), smooth(fy), smooth(fz));
    let (xi, yi, zi) = (xi as i64, yi as i64, zi as i64);
    let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let c = |dx: i64, dy: i64, dz: i64| corner(xi + dx, yi + dy, zi + dz);
    let x0 = lerp(
        lerp(c(0, 0, 0), c(1, 0, 0), sx),
        lerp(c(0, 1, 0), c(1, 1, 0), sx),
        sy,
    );
    let x1 = lerp(
        lerp(c(0, 0, 1), c(1, 0, 1), sx),
        lerp(c(0, 1, 1), c(1, 1, 1), sx),
        sy,
    );
    lerp(x0, x1, sz)
}

/// A generator as a frame source.
pub struct GeneratorSource {
    kind: GeneratorKind,
    speed: f32,
    color: [f32; 4],
    size: (u32, u32),
    /// The shape of the place it is shown in, when that is known.
    aspect: Option<f64>,
    /// How far the pattern has run, carried on smoothly when the speed changes.
    phase: Phase,
    /// How many beats of the song one cycle lasts, for a look that keeps its beat.
    beats_per_cycle: Option<f64>,
    /// Where the song that is heard is, as last told.
    song: Option<SongPlace>,
    /// How it is held on that song's beats.
    lock: SongLock,
    last_t: Option<f64>,
    frame: Option<Arc<Frame>>,
    /// The frame before `frame`: by the time the next one is drawn nothing shows it any
    /// more, and its bytes are drawn into again instead of new ones.
    spare: Option<Arc<Frame>>,
    /// Whether it moves with the music.
    audio_reactive: bool,
    /// What the music is doing, as last told.
    pulse: AudioPulse,
    /// Where its dial is set, for a look with one (`None`: the look's default).
    dial: Option<f32>,
    /// The last Start again it was told of, and whether the next frame starts from the top.
    restart_token: u32,
    start_again: bool,
    /// The last call for its big moment it was told of, whether that is still to be answered,
    /// and when the one that runs now began.
    moment_token: u32,
    asked: bool,
    moment_from: Option<f64>,
    /// What time it is in the show, as last told, for a look that knows the hour.
    hour: Option<ShowHour>,
}

impl GeneratorSource {
    /// Creates a generator rendering at its [`native_size`].
    pub fn new(kind: GeneratorKind, speed: f32, color: [f32; 4]) -> Self {
        Self {
            kind,
            speed,
            color,
            size: native_size(kind),
            aspect: None,
            phase: Phase::new(kind.safe_speed(speed)),
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            start_again: false,
            moment_token: 0,
            asked: false,
            moment_from: None,
            hour: None,
            song: None,
            lock: SongLock::default(),
            last_t: None,
            frame: None,
            spare: None,
            audio_reactive: false,
            pulse: AudioPulse::QUIET,
        }
    }

    /// The same generator, moving with the music when `on` is true.
    #[must_use]
    pub fn with_audio_reactive(mut self, on: bool) -> Self {
        self.audio_reactive = on;
        self
    }

    /// The same generator, one cycle lasting `beats` beats of the song that is heard.
    #[must_use]
    pub fn with_beats_per_cycle(mut self, beats: Option<f64>) -> Self {
        self.beats_per_cycle = beats;
        self
    }

    /// The same generator with its dial at `dial`, having seen Start again `restart_token`
    /// times already (a source opened again does not start again by itself).
    #[must_use]
    pub fn with_dial(mut self, dial: Option<f32>, restart_token: u32) -> Self {
        (self.dial, self.restart_token) = (dial, restart_token);
        self
    }

    /// The same generator, having heard `token` calls for its big moment already (a source
    /// opened again does not do it again by itself).
    #[must_use]
    pub fn with_moment(mut self, token: u32) -> Self {
        self.moment_token = token;
        self
    }

    /// How many seconds into its big moment it is at `t`, if it is in one. A call that comes
    /// while one runs is let go, so that a button held down gives one moment after another.
    fn moment(&mut self, t: f64) -> Option<f64> {
        let running = |from: f64| {
            Some(t - from).filter(|into| (0.0..GeneratorKind::MOMENT_SECONDS).contains(into))
        };
        let asked = std::mem::take(&mut self.asked);
        let now = self.moment_from.and_then(running);
        if now.is_none() {
            self.moment_from = asked.then_some(t);
            return self.moment_from.map(|_| 0.0);
        }
        now
    }

    /// The pulse it draws with: what the music is doing when it moves with the music, and
    /// [`AudioPulse::QUIET`] when it does not. A pattern that flashes more than once a second
    /// by itself hears the music softly: the dip between beats would be a flash on top of its
    /// own, and the two together may pass three a second.
    fn drawn_pulse(&self) -> AudioPulse {
        if !self.audio_reactive {
            return AudioPulse::QUIET;
        }
        let own = self
            .kind
            .flashes_per_second(self.kind.safe_speed(self.speed));
        if own.is_some_and(|rate| rate > 1.0) {
            self.pulse.softened()
        } else {
            self.pulse
        }
    }

    /// Updates the parameters without resetting time: a new speed carries the pattern on from
    /// where it is, without a jump. However fast it is set, it runs no faster than is safe to
    /// show ([`GeneratorKind::safe_speed`]).
    pub fn configure(&mut self, speed: f32, color: [f32; 4]) {
        if (speed, color) != (self.speed, self.color) {
            self.phase.set_speed(self.kind.safe_speed(speed));
            self.speed = speed;
            self.color = color;
            self.last_t = None;
        }
    }

    /// The size its pictures are drawn at.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }
}

impl FrameSource for GeneratorSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        if self.speed == 0.0 && self.last_t.is_some() && self.frame.is_some() {
            return self.frame.clone();
        }
        if self.last_t != Some(t) || self.frame.is_none() {
            if let Some(spare) = self.spare.take().and_then(|f| Arc::try_unwrap(f).ok()) {
                scratch::give_rgba(spare.rgba);
            }
            if std::mem::take(&mut self.start_again) {
                self.phase.put(t, 0.0);
            }
            let phase = self.lock.phase(
                &mut self.phase,
                t,
                self.song,
                self.beats_per_cycle
                    .map(|b| b.max(self.kind.fewest_beats_per_cycle())),
                self.kind.cycle().map(|(seconds, _)| seconds),
            );
            let tuning = helpers::Tuning {
                dial: self.dial,
                hour: self.hour.filter(|_| self.kind.knows_the_hour()),
            };
            let (w, h) = self.size;
            let pulse = self.drawn_pulse();
            let told = big_days::Told {
                dial: self.dial,
                moment: self.moment(t),
            };
            let canvas = Canvas::new(w, h);
            let next = big_days::render(self.kind, phase, canvas, self.color, pulse, told);
            let next = Arc::new(next.unwrap_or_else(|| {
                helpers::render_tuned(self.kind, phase, self.color, w, h, pulse, tuning)
            }));
            self.spare = self.frame.replace(next);
            self.last_t = Some(t);
        }
        self.frame.clone()
    }
    fn is_live(&self) -> bool {
        true
    }
    fn rests(&self) -> bool {
        true
    }
    fn set_playback(&mut self, _playback: &Playback) {}
    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::Generator {
            pattern,
            speed,
            color,
            audio_reactive,
            beats_per_cycle,
            dial,
            restart_token,
            own,
        } = kind
        {
            if own.moment_token != self.moment_token {
                // Undo and an older cue bring an older count back: nobody asked for that one.
                let newer = own.moment_token.wrapping_sub(self.moment_token) < u32::MAX / 2;
                self.asked |= newer && self.kind.moment().is_some();
                self.moment_token = own.moment_token;
                self.last_t = None;
            }
            if (*dial, *restart_token) != (self.dial, self.restart_token) {
                self.start_again |= *restart_token != self.restart_token;
                (self.dial, self.restart_token) = (*dial, *restart_token);
                self.last_t = None;
            }
            if *beats_per_cycle != self.beats_per_cycle {
                self.beats_per_cycle = *beats_per_cycle;
                self.last_t = None;
            }
            if *audio_reactive != self.audio_reactive {
                let before = self.drawn_pulse();
                self.audio_reactive = *audio_reactive;
                if self.drawn_pulse() != before {
                    self.last_t = None;
                }
            }
            if *pattern != self.kind {
                self.kind = *pattern;
                self.phase.set_speed(pattern.safe_speed(self.speed));
                self.size = size_for(*pattern, self.aspect);
                self.last_t = None;
            }
            self.configure(*speed, *color);
        }
    }
    fn set_audio_pulse(&mut self, pulse: AudioPulse) {
        let before = self.drawn_pulse();
        self.pulse = pulse.clamped();
        if self.drawn_pulse() != before {
            self.last_t = None;
        }
    }
    fn set_song_place(&mut self, place: Option<SongPlace>) {
        // The next frame is drawn for another time than the last: it needs no telling.
        self.song = place;
    }
    fn set_hour(&mut self, hour: Option<ShowHour>) {
        // Likewise: the hour moves on with the frames, and only a look that knows it reads it.
        self.hour = hour;
    }
    fn set_shown_aspect(&mut self, aspect: Option<f64>) -> bool {
        self.aspect = aspect;
        let size = size_for(self.kind, aspect);
        if size == self.size {
            return false;
        }
        self.size = size;
        self.last_t = None;
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn every_generator_is_deterministic_and_consistent() {
        for kind in GeneratorKind::ALL {
            let a = render(kind, 1.25, [1.0, 0.5, 0.25, 1.0], 32);
            let b = render(kind, 1.25, [1.0, 0.5, 0.25, 1.0], 32);
            assert_eq!(a, b, "{kind:?} is deterministic");
            assert!(a.is_consistent());
            let later = render(kind, 2.3, [1.0, 0.5, 0.25, 1.0], 32);
            assert_ne!(a, later, "{kind:?} animates");
            assert!(a.rgba.chunks_exact(4).all(|p| p[3] == 255));
            let tinted = render(kind, 1.25, [0.0, 1.0, 0.0, 0.5], 32);
            assert!(
                tinted
                    .rgba
                    .chunks_exact(4)
                    .all(|p| p[0] == 0 && p[3] == 128),
                "{kind:?} honours the tint and alpha"
            );
        }
        assert_eq!(
            render(GeneratorKind::Plasma, 0.0, [1.0; 4], 1).width,
            2,
            "size is clamped to 2"
        );
    }

    /// How long each generator takes to draw one frame at the size the show uses: the best of
    /// a few tries, so a busy computer does not blur it.
    fn costs() -> Vec<(GeneratorKind, std::time::Duration)> {
        GeneratorKind::ALL
            .into_iter()
            .map(|kind| {
                let (w, h) = native_size(kind);
                let best = (0..5)
                    .map(|i| {
                        let start = std::time::Instant::now();
                        let frame = render_sized(kind, 1.0 + f64::from(i) * 0.37, [1.0; 4], w, h);
                        std::hint::black_box(frame);
                        start.elapsed()
                    })
                    .min()
                    .unwrap();
                (kind, best)
            })
            .collect()
    }

    /// Prints what every generator costs, then a look with its dial, one told the hour and the
    /// drawing helpers: `cargo test -p lumap-sources -- --ignored --nocapture generator_costs`.
    #[test]
    #[ignore = "prints timings; run on purpose"]
    #[allow(clippy::print_stderr)]
    fn generator_costs() {
        let mut all = costs();
        all.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
        for (kind, t) in all {
            eprintln!("{:>8.2} ms  {kind:?}", t.as_secs_f64() * 1000.0);
        }
        // A look with its dial, one that knows the hour, and the drawing helpers.
        for (what, t) in helpers::costs() {
            eprintln!("{:>8.2} ms  {what}", t.as_secs_f64() * 1000.0);
        }
    }

    /// Every lit generator is drawn again on every frame of a show, so one that costs far more
    /// than the rest makes the whole show stutter while it is up. The night sky did: a tenth of
    /// a second a frame, thirty times the others. Compared with the others rather than with a
    /// clock, so a slow computer and an unoptimised build pass alike.
    #[test]
    fn no_generator_costs_many_times_what_the_others_do() {
        let mut all = costs();
        all.sort_by_key(|(_, t)| *t);
        let middle = all[all.len() / 2].1;
        let (slowest, cost) = all[all.len() - 1];
        assert!(
            cost <= middle * 10,
            "{slowest:?} takes {cost:?} a frame; a generator in the middle takes {middle:?}"
        );
    }

    #[test]
    fn strobe_flashes_and_radar_sweeps() {
        let on = render(GeneratorKind::Strobe, 0.0, [1.0; 4], 4);
        let off = render(GeneratorKind::Strobe, 0.3, [1.0; 4], 4);
        assert_eq!(on.pixel(0, 0)[0], 255);
        assert_eq!(off.pixel(0, 0)[0], 0);
        let r = render(GeneratorKind::Radar, 0.0, [1.0; 4], 64);
        assert_eq!(r.pixel(0, 0), [0, 0, 0, 255], "outside the dish is black");
        assert!(r.pixel(32, 32)[0] > 0);
    }

    #[test]
    fn helpers() {
        assert_eq!(hsv_to_rgb(0.0, 1.0, 1.0), [1.0, 0.0, 0.0]);
        assert_eq!(hsv_to_rgb(1.0 / 3.0, 1.0, 1.0)[1], 1.0);
        assert_eq!(hsv_to_rgb(2.0 / 3.0, 1.0, 1.0)[2], 1.0);
        for h in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let rgb = hsv_to_rgb(h, 1.0, 1.0);
            assert!(rgb.iter().all(|c| (0.0..=1.0).contains(c)));
        }
        let n = value_noise(0.5, 0.5, 0.5);
        assert!((0.0..=1.0).contains(&n));
        assert_eq!(
            value_noise(1.0, 2.0, 3.0),
            hash(1, 2, 3),
            "lattice points hit the hash"
        );
    }

    #[test]
    fn source_caches_per_time_and_reconfigures() {
        let mut g = GeneratorSource::new(GeneratorKind::Noise, 1.0, [1.0; 4]);
        assert!(g.is_live());
        let a = g.frame(1.0).unwrap();
        let b = g.frame(1.0).unwrap();
        assert!(Arc::ptr_eq(&a, &b), "same time, same frame");
        let c = g.frame(1.5).unwrap();
        assert!(!Arc::ptr_eq(&a, &c));
        g.configure(2.0, [1.0; 4]);
        let d = g.frame(1.5).unwrap();
        assert!(!Arc::ptr_eq(&c, &d), "reconfiguring re-renders");
        g.configure(2.0, [1.0; 4]);
        let e = g.frame(1.5).unwrap();
        assert!(Arc::ptr_eq(&d, &e));
        g.set_playback(&Playback::default());
        FrameSource::configure(
            &mut g,
            &SourceKind::Generator {
                pattern: GeneratorKind::Radar,
                speed: 2.0,
                color: [1.0; 4],
                audio_reactive: false,
                beats_per_cycle: None,
                dial: None,
                restart_token: 0,
                own: lumap_core::project::LookTuning::default(),
            },
        );
        let f = g.frame(1.5).unwrap();
        assert!(!Arc::ptr_eq(&e, &f), "a new pattern re-renders");
        FrameSource::configure(&mut g, &SourceKind::Solid { color: [0.0; 4] });
        assert!(
            Arc::ptr_eq(&f, &g.frame(1.5).unwrap()),
            "foreign kinds are ignored"
        );
    }

    #[test]
    fn a_speed_changed_mid_show_carries_the_pattern_on_without_a_jump() {
        let ink = [1.0; 4];
        let mut g = GeneratorSource::new(GeneratorKind::Plasma, 1.0, ink);
        let before = g.frame(120.0).unwrap();
        assert_eq!(
            *before,
            render_sized(GeneratorKind::Plasma, 120.0, ink, 256, 256)
        );
        g.configure(3.0, ink);
        // The same instant is the same picture, not the one 240 seconds on.
        assert_eq!(*g.frame(120.0).unwrap(), *before);
        // Half a second later it has run a second and a half.
        assert_eq!(
            *g.frame(120.5).unwrap(),
            render_sized(GeneratorKind::Plasma, 121.5, ink, 256, 256)
        );
        // A new colour alone keeps the pattern where it is.
        g.configure(3.0, [0.5; 4]);
        assert_eq!(
            *g.frame(120.5).unwrap(),
            render_sized(GeneratorKind::Plasma, 121.5, [0.5; 4], 256, 256)
        );
    }

    #[test]
    fn silence_draws_every_look_as_it_always_has() {
        for kind in GeneratorKind::ALL {
            assert_eq!(
                render_live(kind, 1.7, [1.0, 0.5, 0.25, 1.0], 24, 20, AudioPulse::QUIET),
                render_sized(kind, 1.7, [1.0, 0.5, 0.25, 1.0], 24, 20),
                "{kind:?}"
            );
        }
        // A look with no beat of its own breathes with the song: dimmer between beats, as
        // bright as ever on one.
        let between = AudioPulse {
            env: 0.8,
            bass: 0.6,
            beat_phase: 0.5,
            beat_hit: 0.0,
        };
        let on_beat = AudioPulse {
            beat_hit: 1.0,
            beat_phase: 0.0,
            ..between
        };
        let plain = render_sized(GeneratorKind::Plasma, 1.7, [1.0; 4], 32, 32);
        assert_eq!(
            render_live(GeneratorKind::Plasma, 1.7, [1.0; 4], 32, 32, on_beat),
            plain
        );
        let dipped = render_live(GeneratorKind::Plasma, 1.7, [1.0; 4], 32, 32, between);
        assert_eq!(
            dipped,
            render_sized(GeneratorKind::Plasma, 1.7, [0.7, 0.7, 0.7, 1.0], 32, 32)
        );
    }

    #[test]
    fn only_an_audio_reactive_generator_moves_with_the_music() {
        let ink = [1.0; 4];
        let beat = AudioPulse {
            env: 0.7,
            bass: 0.5,
            beat_phase: 0.0,
            beat_hit: 1.0,
        };
        let kind = GeneratorKind::LissajousLaser;
        let mut deaf = GeneratorSource::new(kind, 1.0, ink);
        deaf.set_audio_pulse(beat);
        assert_eq!(
            *deaf.frame(2.0).unwrap(),
            render_sized(kind, 2.0, ink, 256, 256)
        );

        let mut hearing = GeneratorSource::new(kind, 1.0, ink).with_audio_reactive(true);
        let quiet = hearing.frame(2.0).unwrap();
        assert_eq!(*quiet, render_sized(kind, 2.0, ink, 256, 256));
        // The same instant is drawn again for a beat, and again for silence.
        hearing.set_audio_pulse(beat);
        let loud = hearing.frame(2.0).unwrap();
        assert!(!Arc::ptr_eq(&quiet, &loud));
        assert_eq!(*loud, render_live(kind, 2.0, ink, 256, 256, beat));
        hearing.set_audio_pulse(beat);
        assert!(
            Arc::ptr_eq(&loud, &hearing.frame(2.0).unwrap()),
            "same pulse"
        );
        hearing.set_audio_pulse(AudioPulse::QUIET);
        assert_eq!(*hearing.frame(2.0).unwrap(), *quiet);

        // A held pattern (speed 0) still answers the beat.
        let mut held = GeneratorSource::new(kind, 0.0, ink).with_audio_reactive(true);
        let still = held.frame(1.0).unwrap();
        held.set_audio_pulse(beat);
        assert_ne!(*held.frame(1.0).unwrap(), *still);

        // The switch comes from the project, and turning it off draws the look plain again.
        let mut g = GeneratorSource::new(kind, 1.0, ink);
        g.set_audio_pulse(beat);
        let source = |audio_reactive| SourceKind::Generator {
            pattern: kind,
            speed: 1.0,
            color: ink,
            audio_reactive,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        };
        FrameSource::configure(&mut g, &source(true));
        assert_eq!(
            *g.frame(3.0).unwrap(),
            render_live(kind, 3.0, ink, 256, 256, beat)
        );
        FrameSource::configure(&mut g, &source(false));
        assert_eq!(
            *g.frame(3.0).unwrap(),
            render_sized(kind, 3.0, ink, 256, 256)
        );
    }

    #[test]
    fn a_look_that_keeps_the_beat_is_drawn_where_the_song_is() {
        let ink = [1.0; 4];
        let kind = GeneratorKind::Disco;
        let song = SongPlace {
            beats: 33.5,
            bpm: 120.0,
        };
        let mut free = GeneratorSource::new(kind, 1.0, ink);
        free.set_song_place(Some(song));
        assert_eq!(
            *free.frame(2.0).unwrap(),
            render_sized(kind, 2.0, ink, 256, 256),
            "it was not asked to"
        );
        let mut held = GeneratorSource::new(kind, 1.0, ink).with_beats_per_cycle(Some(1.0));
        held.set_song_place(Some(song));
        // Half way through the thirty-fourth beat, at half a second a cycle.
        assert_eq!(
            *held.frame(2.0).unwrap(),
            render_sized(kind, 16.75, ink, 256, 256)
        );
        held.set_song_place(None);
        assert_eq!(
            *held.frame(2.25).unwrap(),
            render_sized(kind, 17.0, ink, 256, 256),
            "and runs on from there"
        );
        // The switch comes from the project.
        FrameSource::configure(
            &mut free,
            &SourceKind::Generator {
                pattern: kind,
                speed: 1.0,
                color: ink,
                audio_reactive: false,
                beats_per_cycle: Some(1.0),
                dial: None,
                restart_token: 0,
                own: lumap_core::project::LookTuning::default(),
            },
        );
        assert_eq!(
            *free.frame(9.0).unwrap(),
            render_sized(kind, 16.75, ink, 256, 256)
        );
    }

    #[test]
    fn a_running_generator_draws_into_the_bytes_of_a_frame_nothing_shows_any_more() {
        let ink = [1.0; 4];
        let mut g = GeneratorSource::new(GeneratorKind::Plasma, 1.0, ink);
        // The first two frames are new. Nothing holds them afterwards, as when the show has
        // moved on to the next.
        drop(g.frame(0.0).unwrap());
        drop(g.frame(1.0).unwrap());
        let made = scratch::made();
        for i in 2..8 {
            drop(g.frame(f64::from(i)).unwrap());
        }
        assert_eq!(scratch::made(), made, "no new frame bytes once it runs");
        let last = g.frame(7.0).unwrap();
        assert_eq!(
            *last,
            render_sized(GeneratorKind::Plasma, 7.0, ink, 256, 256)
        );
    }

    #[test]
    fn the_kinetic_column_and_the_night_sky_reuse_their_layers_and_draw_the_same() {
        for kind in [GeneratorKind::KineticColumn, GeneratorKind::Stars] {
            // Small enough to be drawn on this thread alone, so nothing else holds a layer.
            let first = render_sized(kind, 0.5, [1.0; 4], 64, 64);
            let expected = first.clone();
            scratch::give_rgba(first.rgba);
            let made = scratch::made();
            for _ in 0..4 {
                let again = render_sized(kind, 0.5, [1.0; 4], 64, 64);
                assert_eq!(again, expected, "{kind:?}");
                scratch::give_rgba(again.rgba);
            }
            assert_eq!(scratch::made(), made, "{kind:?} makes no new buffers");
        }
    }

    #[test]
    fn a_picture_is_drawn_at_the_shape_it_is_asked_for() {
        for kind in GeneratorKind::ALL {
            // The strobe is one colour all over, and says so with four pixels.
            if kind == GeneratorKind::Strobe {
                continue;
            }
            for (w, h) in [(40, 40), (64, 36), (36, 64)] {
                let f = render_sized(kind, 0.7, [1.0; 4], w, h);
                assert_eq!((f.width, f.height), (w, h), "{kind:?}");
                assert!(f.is_consistent());
            }
            let square = render(kind, 0.7, [1.0; 4], 40);
            assert_eq!(
                square,
                render_sized(kind, 0.7, [1.0; 4], 40, 40),
                "{kind:?}"
            );
        }
        let strobe = render_sized(GeneratorKind::Strobe, 0.0, [1.0; 4], 64, 36);
        assert!(strobe.rgba.chunks_exact(4).all(|p| p == [255; 4]));
    }

    #[test]
    fn a_generator_takes_the_shape_of_its_place_and_a_tall_photograph_keeps_its_own() {
        // Nothing known about the place: square, or the photograph's shape.
        assert_eq!(native_size(GeneratorKind::Plasma), (256, 256));
        assert_eq!(size_for(GeneratorKind::Plasma, None), (256, 256));
        assert_eq!(size_for(GeneratorKind::NeonSubway, None), (256, 456));
        // A 16:9 wall, a tall door and a square: about the same number of pixels each.
        assert_eq!(
            size_for(GeneratorKind::Plasma, Some(16.0 / 9.0)),
            (341, 192)
        );
        assert_eq!(size_for(GeneratorKind::Hearts, Some(0.5)), (181, 362));
        assert_eq!(size_for(GeneratorKind::Radar, Some(1.0)), (256, 256));
        assert_eq!(size_for(GeneratorKind::Radar, Some(f64::NAN)), (256, 256));
        // A photograph is not reshaped by the place it is shown in.
        for aspect in [None, Some(16.0 / 9.0), Some(0.3)] {
            assert_eq!(size_for(GeneratorKind::NeonSubway, aspect), (256, 456));
            assert_eq!(size_for(GeneratorKind::KyotoWindow, aspect), (256, 384));
            assert_eq!(
                size_for(GeneratorKind::CathedralCorridor, aspect),
                (224, 456)
            );
            assert_eq!(size_for(GeneratorKind::EscherStairwell, aspect), (288, 384));
        }

        let mut g = GeneratorSource::new(GeneratorKind::Radar, 1.0, [1.0; 4]);
        assert_eq!(g.size(), (256, 256));
        let square = g.frame(1.0).unwrap();
        assert_eq!((square.width, square.height), (256, 256));
        assert!(!g.set_shown_aspect(None), "nothing changed");
        assert!(
            !g.set_shown_aspect(Some(1.0)),
            "a square place is a square picture"
        );
        assert!(Arc::ptr_eq(&square, &g.frame(1.0).unwrap()));
        assert!(g.set_shown_aspect(Some(16.0 / 9.0)));
        assert_eq!(g.size(), (341, 192));
        let wide = g.frame(1.0).unwrap();
        assert_eq!((wide.width, wide.height), (341, 192), "drawn again at once");
        assert!(!g.set_shown_aspect(Some(16.0 / 9.0)), "the same place");
        assert!(Arc::ptr_eq(&wide, &g.frame(1.0).unwrap()));
        // Another pattern is drawn for the same place; a photograph at its own shape; and
        // back from the photograph the place is remembered.
        let pattern = |pattern| SourceKind::Generator {
            pattern,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        };
        FrameSource::configure(&mut g, &pattern(GeneratorKind::Bricks));
        assert_eq!(g.size(), (341, 192));
        FrameSource::configure(&mut g, &pattern(GeneratorKind::PaperForest));
        assert_eq!(g.size(), (256, 456));
        let tall = g.frame(1.0).unwrap();
        assert_eq!((tall.width, tall.height), (256, 456));
        assert!(
            !g.set_shown_aspect(Some(2.0)),
            "a photograph keeps its shape"
        );
        FrameSource::configure(&mut g, &pattern(GeneratorKind::Stars));
        assert_eq!(g.size(), (362, 181));
        assert!(g.set_shown_aspect(None));
        assert_eq!(g.size(), (256, 256));
    }
}
