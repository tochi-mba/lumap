//! Procedural animated sources, rendered on the CPU so the oracle can test them.

mod architectural;
mod big_days;
mod canvas;
mod door;
mod fitted;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod flash_tests;
pub mod glow;
mod hearth;
mod helpers;
mod illusions;
mod lattice;
mod library;
mod looks;
mod nature;
mod scenes;
mod scenes_odyssey;
mod scratch;
mod seasonal;
mod sing;
pub mod sing_door;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod wall_tests;
mod window;

#[doc(hidden)]
pub use sing::sheet as sing_sheet;

use crate::bands::Bands;
use crate::phase::Phase;
use crate::song_lock::SongLock;
use crate::{AudioPulse, Frame, FrameSource, ShowHour, SongPlace};
pub(crate) use canvas::cover;
use canvas::Canvas;
use lattice::Lattice;
use lumap_core::project::{
    FitMode, GeneratorKind, Playback, SourceKind, STROBE_FLASHES_PER_SECOND,
};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Side length of a generated frame that is square.
pub const GENERATOR_SIZE: u32 = 256;

/// How long a look whose dial sets its length stays at its beginning after the dial last moved,
/// in seconds of the show. A fast look comes up in a fifth of a second: started again by each
/// step of a slow drag without this, it would flash.
const DIAL_SETTLES: f64 = 0.5;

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

/// One picture of a look: everything both renderers need to draw it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookPicture {
    /// Which look.
    pub kind: GeneratorKind,
    /// How far it has run in seconds, its speed already counted in.
    pub time: f64,
    /// Tint, straight RGBA in `0..=1`.
    pub color: [f32; 4],
    /// What the music is doing.
    pub pulse: AudioPulse,
    /// Pixels across; under two is drawn as two.
    pub width: u32,
    /// Pixels down; under two is drawn as two.
    pub height: u32,
}
impl LookPicture {
    /// The picture as the processor draws it: what the card's must look like.
    #[must_use]
    pub fn by_processor(&self) -> Frame {
        render_live(
            self.kind,
            self.time,
            self.color,
            self.width,
            self.height,
            self.pulse,
        )
    }
    /// Drawn pixel size, clamped to at least 2x2.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.width.max(2), self.height.max(2))
    }
    /// Bit-exact value equality for scene-diff caching (treats NaN consistently).
    #[must_use]
    pub fn same_value(&self, other: &Self) -> bool {
        let p = |a: AudioPulse| [a.env, a.bass, a.beat_phase, a.beat_hit].map(f32::to_bits);
        self.kind == other.kind
            && self.time.to_bits() == other.time.to_bits()
            && self.color.map(f32::to_bits) == other.color.map(f32::to_bits)
            && p(self.pulse) == p(other.pulse)
            && (self.width, self.height) == (other.width, other.height)
    }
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
/// when that is not known). A tall photograph is drawn at its own shape and size and fitted to
/// the place: cut a little, or whole with its reflection beside it. Every other kind takes the
/// shape of the place, for about as many pixels as its square picture has, and draws what must
/// stay round (a dish, a moon, a heart) round in it.
pub fn size_for(kind: GeneratorKind, aspect: Option<f64>) -> (u32, u32) {
    size_chosen(kind, aspect, None)
}

/// [`size_for`] a place where a person chose how pictures sit on it (`None`: nobody has). Only
/// a tall photograph asks: every other kind has the shape of its place already.
fn size_chosen(kind: GeneratorKind, aspect: Option<f64>, chosen: Option<FitMode>) -> (u32, u32) {
    let native = native_size(kind);
    match aspect {
        // Grains this fine need the pixels.
        Some(aspect) if kind == GeneratorKind::SingToTheDoor => {
            crate::size_at_aspect(aspect, sing::SIDE)
        }
        Some(aspect) if big_days::draws(kind) => big_days::size_for(aspect),
        Some(aspect) if native == (GENERATOR_SIZE, GENERATOR_SIZE) => {
            crate::size_at_aspect(aspect, GENERATOR_SIZE)
        }
        Some(aspect) => fitted::size(native, aspect, chosen),
        None => native,
    }
}

/// Renders a pattern at time `t` (seconds, already scaled by speed) tinted with `color`, as a
/// square picture `size` pixels a side.
pub fn render(kind: GeneratorKind, t: f64, color: [f32; 4], size: u32) -> Frame {
    render_sized(kind, t, color, size, size)
}

/// Whether `kind` receives the shared quarter-size bright-pass glow pass.
/// Hard-edge mask, strobe, peak-exact, built-in-glow (`Hearts`), symmetry-checked
/// (`FrostCrystal`), dial-exact (`Stars`), heavy-CPU (`CathedralCorridor`), and composite
/// (`TheLift`, which caps brightness at 0.92, draws its own dial halos, and already glows its
/// inner floor scenes through `render_sized`) looks are excluded so their invariants and frame
/// budget stay exact. Plasma uses its own shader and stays identical on CPU and GPU.
fn uses_shared_glow(kind: GeneratorKind) -> bool {
    matches!(
        kind,
        GeneratorKind::Fire
            | GeneratorKind::Candle
            | GeneratorKind::HearthEmbers
            | GeneratorKind::SolarNebula
            | GeneratorKind::InkFlow
            | GeneratorKind::Aurora
            | GeneratorKind::AutumnLanterns
            | GeneratorKind::CherryDrift
            | GeneratorKind::Water
            | GeneratorKind::Kaleidoscope
            | GeneratorKind::LissajousLaser
            | GeneratorKind::AstrolabeVault
            | GeneratorKind::KyotoWindow
            | GeneratorKind::AbyssalHallway
            | GeneratorKind::OrbitalAirlock
            | GeneratorKind::EscherStairwell
            | GeneratorKind::MonolithRift
            | GeneratorKind::NocturnalAlley
            | GeneratorKind::GhibliWorkshop
            | GeneratorKind::NeonSubway
            | GeneratorKind::PaperForest
            | GeneratorKind::UkiyoeStorm
            | GeneratorKind::StainedGlassWaltz
            | GeneratorKind::StopmotionVillage
    )
}

/// Applies the shared quarter-size glow pass when `kind` uses it, keeping the outermost
/// 1-pixel border true black for projection surfaces.
fn finish_frame(kind: GeneratorKind, mut frame: Frame) -> Frame {
    if uses_shared_glow(kind) {
        glow::apply_inside_border(&mut frame, glow::DEFAULT_THRESHOLD, glow::DEFAULT_STRENGTH);
    }
    frame
}

/// Renders a fixed-aspect tall scene unstretched onto `width` by `height`: crops evenly when
/// the shapes are within [`scenes::ASPECT_CROP_LIMIT`], or shows the whole scene with soft
/// mirrored side fills otherwise. Returns `None` for non-tall kinds or matching aspect ratios.
fn fit_tall_scene(
    kind: GeneratorKind,
    t: f64,
    color: [f32; 4],
    width: u32,
    height: u32,
) -> Option<Frame> {
    let native = native_size(kind);
    if native == (GENERATOR_SIZE, GENERATOR_SIZE) {
        return None;
    }
    let (dst_w, dst_h) = (width.max(2), height.max(2));
    let src_aspect = f64::from(native.0) / f64::from(native.1);
    let dst_aspect = f64::from(dst_w) / f64::from(dst_h);
    let ratio = (src_aspect / dst_aspect).max(dst_aspect / src_aspect);
    if ratio <= 1.01 {
        return None;
    }
    let fit = scenes::aspect_fit(src_aspect, dst_aspect);
    let (inner_w, inner_h) = match (fit, dst_aspect >= src_aspect) {
        (scenes::AspectFit::Crop, true) | (scenes::AspectFit::MirrorSides, false) => (
            dst_w,
            (f64::from(dst_w) / src_aspect).round().max(2.0) as u32,
        ),
        (scenes::AspectFit::Crop, false) | (scenes::AspectFit::MirrorSides, true) => (
            (f64::from(dst_h) * src_aspect).round().max(2.0) as u32,
            dst_h,
        ),
    };
    let raw = looks::render(kind, t, Canvas::new(inner_w, inner_h), color)?;
    let mut fitted = scenes::fit_frame(&raw, dst_w, dst_h);
    if fit == scenes::AspectFit::Crop {
        scenes::zero_rgb_border(&mut fitted);
    }
    Some(fitted)
}

/// Renders a pattern at time `t` (seconds, already scaled by speed) tinted with `color`, as a
/// picture `width` by `height` pixels: what fills a surface (bricks, windows) fills the
/// picture, and what must keep its shape (a circle, a heart, a tall photograph) keeps it.
pub fn render_sized(
    kind: GeneratorKind,
    t: f64,
    color: [f32; 4],
    width: u32,
    height: u32,
) -> Frame {
    if kind == GeneratorKind::SingToTheDoor {
        return sing::render(t, (width, height), color);
    }
    if let Some(frame) = fit_tall_scene(kind, t, color, width, height) {
        return finish_frame(kind, frame);
    }
    let c = Canvas::new(width, height);
    if let Some(frame) = moving(kind, t, c, color, AudioPulse::QUIET) {
        return finish_frame(kind, frame);
    }
    if let Some(frame) = looks::render(kind, t, c, color) {
        return finish_frame(kind, frame);
    }
    let frame = match kind {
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
    };
    finish_frame(kind, frame)
}

/// Renders the generators that answer the music themselves (the architectural, hearth,
/// seasonal and Library looks), or `None` for any other kind.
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
        .or_else(|| library::render(kind, t, c, color, pulse))
        .map(|frame| finish_frame(kind, frame))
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
        return finish_frame(kind, frame);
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
    /// How a person chose that pictures sit on that place, when somebody has.
    fit: Option<FitMode>,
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
    /// When a dial that sets the look's length last moved: it waits at its beginning until the
    /// dial has been still for [`DIAL_SETTLES`].
    dial_moved: Option<f64>,
    /// The last call for its big moment it was told of, whether that is still to be answered,
    /// and when the one that runs now began.
    moment_token: u32,
    asked: bool,
    moment_from: Option<f64>,
    /// What time it is in the show, as last told, for a look that knows the hour.
    hour: Option<ShowHour>,
    /// What only *Sing to the door* needs: what it hears, and its grains.
    singer: sing::Singer,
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
            fit: None,
            phase: Phase::new(kind.safe_speed(speed)),
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            start_again: false,
            dial_moved: None,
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
            singer: sing::Singer::default(),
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

    /// Advances phase and returns `(phase, pulse)` after safe speed, song lock and softened pulse.
    fn step_phase(&mut self, t: f64) -> (f64, AudioPulse) {
        let settling = self
            .dial_moved
            .is_some_and(|at| (0.0..DIAL_SETTLES).contains(&(t - at)));
        if std::mem::take(&mut self.start_again) || settling {
            self.phase.put(t, 0.0);
        }
        let beats = self
            .beats_per_cycle
            .map(|b| b.max(self.kind.fewest_beats_per_cycle()));
        let cycle = self.kind.cycle().map(|(seconds, _)| seconds);
        let phase = self.lock.phase(&mut self.phase, t, self.song, beats, cycle);
        (phase, self.drawn_pulse())
    }
    /// Describes this look at `t` for the graphics card, after safe speed, song lock and
    /// softened pulse. Returns `None` when a dial or the hour is set.
    #[must_use]
    pub fn look_picture(&mut self, t: f64, width: u32, height: u32) -> Option<LookPicture> {
        self.build_look_picture(t, width, height)
    }

    fn build_look_picture(&mut self, t: f64, width: u32, height: u32) -> Option<LookPicture> {
        if self.dial.is_some() || (self.hour.is_some() && self.kind.knows_the_hour()) {
            return None;
        }
        let (time, pulse) = self.step_phase(t);
        Some(LookPicture {
            kind: self.kind,
            time,
            color: self.color,
            pulse,
            width,
            height,
        })
    }
}

impl FrameSource for GeneratorSource {
    fn look_picture(&mut self, t: f64, width: u32, height: u32) -> Option<LookPicture> {
        self.build_look_picture(t, width, height)
    }
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        if self.speed == 0.0 && self.last_t.is_some() && self.frame.is_some() {
            return self.frame.clone();
        }
        if self.last_t != Some(t) || self.frame.is_none() {
            if let Some(spare) = self.spare.take().and_then(|f| Arc::try_unwrap(f).ok()) {
                scratch::give_rgba(spare.rgba);
            }
            let (phase, pulse) = self.step_phase(t);
            let tuning = helpers::Tuning {
                dial: self.dial,
                hour: self.hour.filter(|_| self.kind.knows_the_hour()),
            };
            let (w, h) = self.size;
            let told = big_days::Told {
                dial: self.dial,
                moment: self.moment(t),
            };
            let next = Arc::new(if self.kind == GeneratorKind::SingToTheDoor {
                let speed = self.kind.safe_speed(self.speed);
                self.singer.frame(phase, speed, pulse, (w, h), self.color)
            } else if let Some(frame) =
                big_days::render(self.kind, phase, Canvas::new(w, h), self.color, pulse, told)
            {
                finish_frame(self.kind, frame)
            } else {
                helpers::render_tuned(self.kind, phase, self.color, w, h, pulse, tuning)
            });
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
                // A dial that sets how long the look's round lasts would cut the picture to an
                // unrelated moment at every step of a drag: such a look starts again instead.
                let new_length = *dial != self.dial && pattern.dial_sets_its_length();
                self.start_again |= *restart_token != self.restart_token || new_length;
                if new_length {
                    self.dial_moved = self.phase.last();
                }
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
                self.size = size_chosen(*pattern, self.aspect, self.fit);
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
    fn set_audio_bands(&mut self, bands: Option<Bands>) {
        self.singer.bands = bands;
    }
    fn set_place(&mut self, id: &str, round: bool) {
        self.singer.set_place(id, round);
    }
    fn set_shown_aspect(&mut self, aspect: Option<f64>) -> bool {
        self.aspect = aspect;
        let size = size_chosen(self.kind, aspect, self.fit);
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
#[path = "tests.rs"]
mod tests;
