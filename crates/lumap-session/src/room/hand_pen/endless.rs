//! A drawing without an edge: strokes stay where they were drawn while the wall zooms into them
//! and out again, 2^98 times from one end to the other.
//!
//! No single float can hold a place that finely, so a place is a pair of whole numbers
//! ([`Place`]) and the difference of two is exact. A stroke is one such place and the points
//! round it, measured in the wall as it was when the stroke was drawn. What is on the wall is
//! worked out from the view each time and drawn by the paint of `lumap_vision`.

use super::Paper;
use lumap_core::geom::Vec2;
use lumap_core::project::Brush;
use lumap_vision::image::Rgba;
use lumap_vision::paint::{Canvas, Style};

/// A place in the drawing, in 2^-112 of the first wall's width.
type Place = [i128; 2];
const BITS: f64 = 112.0;
/// How far in the drawing goes, in doublings: 2^22 steps are left across the wall there, a
/// thousand to a pixel of a 4K projector.
const DEEPEST: f64 = 90.0;
/// How far out: the first wall is a 256th of the wall wide there, a few pixels.
const OUTERMOST: f64 = -8.0;
/// The middle of the view stays this near to the first wall: 2^12 walls, which leaves the whole
/// numbers three doublings of room.
const EDGE: i128 = 1 << 124;
/// Half of the first wall.
const HALF_WALL: i128 = 1 << 111;

/// Doublings a second at most, as the to-do asks: a wall that rushes at a person is no fun.
const FASTEST: f64 = 2.0;
/// Seconds in which the view covers most of the way to where the hands have it: it hides the
/// tremble of a hand and is short enough to feel held. Not measured on a wall yet.
const EASE: f64 = 0.12;
/// The most one step moves the view on, in seconds: after a stall it does not leap.
const LONGEST_STEP: f64 = 0.1;
/// Seconds the wall takes to go dark on the way home, and again to come back.
const HOME_HALF: f64 = 1.0;

/// Strokes kept; the oldest go first. The size the to-do names for the time a frame may take.
const MOST_STROKES: usize = 50_000;
/// Points one stroke holds before it carries on as a new one, as in `lumap_vision::paint`.
const MOST_POINTS: usize = 4096;
/// Closest points kept, in pixels, as in `lumap_vision::paint`.
const MIN_STEP: f64 = 1.5;
/// A jump longer than this part of the wall's diagonal starts a new stroke, as in
/// `lumap_vision::paint`. A line that is drawn there is fed to it in shorter pieces.
const JUMP: f64 = 0.25;
const PIECE: f64 = 0.2;
/// Strokes `lumap_vision::paint` is given at once. It drops the oldest over 512.
const AT_ONCE: usize = 480;

/// The most light a stroke gives: below white, however large it grows.
const BRIGHTEST: f32 = 0.85;
/// The thinnest line, in pixels, so that one drawn deep down is still seen from above.
const THINNEST: f64 = 1.0;
/// A stroke smaller than this, in pixels, is one lit pixel.
const SPECK: f64 = 2.0;
/// How far from its line a glowing stroke gives light, in widths, as in `lumap_vision::paint`.
const GLOW: f64 = 2.4;

/// What part of the drawing the wall shows.
#[derive(Debug, Clone, Copy, PartialEq)]
struct View {
    centre: Place,
    /// Doublings in from the first wall.
    depth: f64,
}

const START: View = View {
    centre: [0, 0],
    depth: 0.0,
};

/// `v`, in walls as wide as they are at `depth`, as a difference of places.
fn exact(v: Vec2, depth: f64) -> Place {
    let k = (BITS - depth).exp2();
    [(v.x * k).round() as i128, (v.y * k).round() as i128]
}

/// From `from` to `to` in walls as wide as they are at `depth`.
fn walls(from: Place, to: Place, depth: f64) -> Vec2 {
    let k = (depth - BITS).exp2();
    let [x, y] = [0, 1].map(|i| to[i].saturating_sub(from[i]) as f64 * k);
    Vec2::new(x, y)
}

/// `by` further on. A pixel far off the wall may be past the whole numbers: it stops at their end.
fn moved(at: Place, by: Place) -> Place {
    [at[0].saturating_add(by[0]), at[1].saturating_add(by[1])]
}

impl View {
    /// The place under the pixel `at` of a wall of `size`.
    fn place(&self, at: Vec2, size: Vec2) -> Place {
        let from_centre = (at - size * 0.5) * (1.0 / size.x);
        moved(self.centre, exact(from_centre, self.depth))
    }

    /// The pixel that shows `place`.
    fn pixel(&self, place: Place, size: Vec2) -> Vec2 {
        size * 0.5 + walls(self.centre, place, self.depth) * size.x
    }
}

/// The colour and width of the pen; every line glows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ink {
    /// Straight RGBA, `0..=1`.
    pub color: [f32; 4],
    /// Pixels of the wall as it is while the line is drawn.
    pub size: f32,
}

#[derive(Debug, Clone)]
struct Stroke {
    id: u64,
    ink: Ink,
    /// Where it starts; its points are measured from here...
    anchor: Place,
    /// ...in walls as wide as they are at this depth.
    depth: f64,
    points: Vec<Vec2>,
    /// The box round its points.
    lo: Vec2,
    hi: Vec2,
}

impl Stroke {
    fn push(&mut self, p: Vec2) {
        self.points.push(p);
        self.lo = Vec2::new(self.lo.x.min(p.x), self.lo.y.min(p.y));
        self.hi = Vec2::new(self.hi.x.max(p.x), self.hi.y.max(p.y));
    }
}

/// A place somebody holds, or let go of a moment ago while the view was still on its way.
#[derive(Debug, Clone, Copy)]
struct Hold {
    place: Place,
    /// The pixel it is wanted at, and the one the view has brought it to.
    to: Vec2,
    at: Vec2,
    depth: f64,
}

/// The endless drawing and what the wall shows of it.
#[derive(Debug)]
pub(crate) struct Endless {
    width: u32,
    height: u32,
    strokes: Vec<Stroke>,
    ink: Ink,
    down: bool,
    next_id: u64,
    view: View,
    hold: Option<Hold>,
    /// The view the first stroke was drawn in: where the way home leads.
    home: View,
    /// Seconds on the way home.
    going_home: Option<f64>,
    /// The box round the first wall and every finished stroke, which the middle of the view
    /// never leaves: the drawing cannot be pushed out of reach.
    lo: Place,
    hi: Place,
    last_t: Option<f64>,
}

impl Endless {
    /// An empty drawing on a wall of `width` x `height` pixels.
    pub(crate) fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            strokes: Vec::new(),
            ink: Ink {
                color: [1.0; 4],
                size: 4.0,
            },
            down: false,
            next_id: 0,
            view: START,
            hold: None,
            home: START,
            going_home: None,
            lo: [-HALF_WALL; 2],
            hi: [HALF_WALL; 2],
            last_t: None,
        }
    }

    fn size(&self) -> Vec2 {
        Vec2::new(f64::from(self.width.max(1)), f64::from(self.height.max(1)))
    }

    /// Sets how the pen draws from now on; what is drawn keeps its colour and width.
    pub(crate) fn set_ink(&mut self, ink: Ink) {
        self.ink = ink;
    }

    /// How far in the wall is, in doublings.
    pub(crate) fn depth(&self) -> f64 {
        self.view.depth
    }

    /// Takes hold of what the pixel `at` shows. A line under way ends.
    pub(crate) fn grab(&mut self, at: Vec2) {
        if self.going_home.is_some() || !at.is_finite() {
            return;
        }
        self.lift();
        self.hold = Some(Hold {
            place: self.view.place(at, self.size()),
            to: at,
            at,
            depth: self.view.depth,
        });
    }

    /// Wants what was grabbed at the pixel `at`, `depth` doublings in. [`Endless::step`] takes
    /// the view there, also after the hands have let go.
    pub(crate) fn carry(&mut self, at: Vec2, depth: f64) {
        if let Some(hold) = self.hold.as_mut() {
            if at.is_finite() && depth.is_finite() {
                hold.to = at;
                hold.depth = depth.clamp(OUTERMOST, DEEPEST);
            }
        }
    }

    /// Goes back to where the first stroke was drawn. From deep down that is too far to zoom in
    /// two seconds without rushing, so the wall goes dark and comes back there. Nothing is drawn
    /// or held on the way.
    pub(crate) fn go_home(&mut self) {
        self.lift();
        self.hold = None;
        self.going_home.get_or_insert(0.0);
    }

    /// Moves the view on to time `t`, in seconds: once a frame.
    pub(crate) fn step(&mut self, t: f64) {
        let dt = (t - self.last_t.unwrap_or(t)).clamp(0.0, LONGEST_STEP);
        self.last_t = Some(t);
        if let Some(spent) = self.going_home {
            let spent = spent + dt;
            if spent >= HOME_HALF {
                self.view = self.home;
            }
            self.going_home = (spent < 2.0 * HOME_HALF).then_some(spent);
            return;
        }
        let size = self.size();
        let Some(hold) = self.hold.as_mut() else {
            return;
        };
        let part = 1.0 - (-dt / EASE).exp();
        hold.at = hold.at.lerp(hold.to, part);
        self.view.depth +=
            ((hold.depth - self.view.depth) * part).clamp(-FASTEST * dt, FASTEST * dt);
        // The place held is at the pixel `hold.at`: the middle of the view follows from that.
        let to_middle = (size * 0.5 - hold.at) * (1.0 / size.x);
        let centre = moved(hold.place, exact(to_middle, self.view.depth));
        self.view.centre = [
            centre[0].clamp(self.lo[0], self.hi[0]),
            centre[1].clamp(self.lo[1], self.hi[1]),
        ];
    }

    fn lift(&mut self) {
        if self.down {
            self.down = false;
            self.measure();
        }
    }

    /// Measures the box the middle of the view stays in.
    fn measure(&mut self) {
        (self.lo, self.hi) = ([-HALF_WALL; 2], [HALF_WALL; 2]);
        for stroke in &self.strokes {
            let lo = moved(stroke.anchor, exact(stroke.lo, stroke.depth));
            let hi = moved(stroke.anchor, exact(stroke.hi, stroke.depth));
            self.lo = std::array::from_fn(|i| self.lo[i].min(lo[i]).max(-EDGE));
            self.hi = std::array::from_fn(|i| self.hi[i].max(hi[i]).min(EDGE));
        }
    }

    fn start(&mut self, anchor: Place) {
        if self.strokes.is_empty() {
            self.home = self.view;
        }
        if self.strokes.len() >= MOST_STROKES {
            self.strokes.remove(0);
        }
        self.strokes.push(Stroke {
            id: self.next_id,
            ink: self.ink,
            anchor,
            depth: self.view.depth,
            points: vec![Vec2::ZERO],
            lo: Vec2::ZERO,
            hi: Vec2::ZERO,
        });
        self.next_id += 1;
        self.down = true;
    }

    /// Draws to the pixel `at`, or starts a line there.
    fn line_to(&mut self, at: Vec2) {
        let size = self.size();
        let place = self.view.place(at, size);
        let mut carries_on = None;
        if let Some(stroke) = self.strokes.last_mut().filter(|_| self.down) {
            let p = walls(stroke.anchor, place, stroke.depth);
            let last = stroke.points.last().copied().unwrap_or_default();
            let far = last.distance(p) * size.x;
            if far <= JUMP * size.length() {
                if far < MIN_STEP {
                    return;
                }
                if stroke.ink == self.ink && stroke.points.len() < MOST_POINTS {
                    stroke.push(p);
                    return;
                }
                carries_on = Some(moved(stroke.anchor, exact(last, stroke.depth)));
            }
        }
        self.start(carries_on.unwrap_or(place));
        if carries_on.is_some() {
            if let Some(stroke) = self.strokes.last_mut() {
                stroke.push(walls(stroke.anchor, place, stroke.depth));
            }
        }
    }

    /// How much of its light the wall gives: it dips on the way home.
    fn light(&self) -> f32 {
        self.going_home
            .map_or(1.0, |s| (1.0 - s / HOME_HALF).abs().min(1.0) as f32)
    }

    /// Draws what the wall shows into `out`.
    pub(crate) fn render(&self, out: &mut Rgba) {
        let size = self.size();
        let mut layers = Layers::new(self.width, self.height, out);
        let mut specks = Vec::new();
        for stroke in &self.strokes {
            let zoom = (self.view.depth - stroke.depth).exp2();
            let wide = f64::from(stroke.ink.size).max(0.0) * zoom;
            let light = BRIGHTEST * self.light() * room_left(wide / size.y);
            if light.is_nan() || light <= 0.0 {
                continue;
            }
            let scale = zoom * size.x;
            let origin = self.view.pixel(stroke.anchor, size);
            let (lo, hi) = (origin + stroke.lo * scale, origin + stroke.hi * scale);
            let reach = wide.max(THINNEST) * GLOW + 1.0;
            let near = Vec2::new(-reach, -reach);
            let far = Vec2::new(size.x + reach, size.y + reach);
            if hi.x < near.x || hi.y < near.y || lo.x > far.x || lo.y > far.y {
                continue;
            }
            let [r, g, b, a] = stroke.ink.color;
            let color = [r, g, b, a * light];
            if (hi.x - lo.x).max(hi.y - lo.y) + wide < SPECK {
                specks.push((lo.lerp(hi, 0.5), color));
                continue;
            }
            layers.canvas.set_style(Style {
                brush: Brush::Neon,
                color,
                size: wide.max(THINNEST) as f32,
            });
            let points = stroke.points.iter().map(|p| origin + *p * scale);
            layers.line(points, (near, far), PIECE * size.length());
        }
        layers.finish();
        for (at, color) in specks {
            speck(out, at, color);
        }
    }
}

impl Paper for Endless {
    fn pen(&mut self, pos: Option<Vec2>, _t: f64) {
        match pos.filter(|p| p.is_finite() && self.going_home.is_none()) {
            Some(at) => {
                // The wall stands still under a pen.
                self.hold = None;
                self.line_to(at);
            }
            None => self.lift(),
        }
    }

    fn mark(&self) -> u64 {
        self.next_id
    }

    fn take_back(&mut self, mark: u64) {
        self.strokes.retain(|s| s.id < mark);
        self.down = false;
        self.measure();
    }
}

/// How much light a stroke as wide as `of_wall` wall heights still gives: all of it until it
/// fills the wall, none two doublings later, so there is clean dark to draw in again.
fn room_left(of_wall: f64) -> f32 {
    (1.0 - of_wall.max(1.0).log2() / 2.0).max(0.0) as f32
}

/// Draws lines through as many canvases as they need, one over the other.
struct Layers<'a> {
    canvas: Canvas,
    layer: Rgba,
    out: &'a mut Rgba,
}

impl<'a> Layers<'a> {
    fn new(width: u32, height: u32, out: &'a mut Rgba) -> Self {
        let canvas = Canvas::new(width, height);
        // An empty canvas makes `out` its size, and dark.
        canvas.render(out, 0.0, 0.0);
        Self {
            canvas,
            layer: Rgba::default(),
            out,
        }
    }

    /// Draws what is in the box from `near` to `far` of the line through `points`, in pieces no
    /// longer than `piece` pixels.
    fn line(
        &mut self,
        mut points: impl Iterator<Item = Vec2>,
        (near, far): (Vec2, Vec2),
        piece: f64,
    ) {
        let Some(mut from) = points.next() else {
            return;
        };
        if self.canvas.strokes() >= AT_ONCE {
            self.flush();
        }
        let mut pen = None;
        let mut alone = true;
        for to in points {
            alone = false;
            let inside = inside(from, to, near, far);
            from = to;
            let Some((a, b)) = inside else {
                self.canvas.pen(None, 0.0);
                pen = None;
                continue;
            };
            if pen != Some(a) {
                self.canvas.pen(None, 0.0);
                if self.canvas.strokes() >= AT_ONCE {
                    self.flush();
                }
                self.canvas.pen(Some(a), 0.0);
            }
            let pieces = (a.distance(b) / piece).ceil().max(1.0) as u32;
            for i in 1..=pieces {
                let part = f64::from(i) / f64::from(pieces);
                self.canvas.pen(Some(a.lerp(b, part)), 0.0);
            }
            pen = Some(b);
        }
        if alone {
            self.canvas.pen(Some(from), 0.0);
        }
        self.canvas.pen(None, 0.0);
    }

    /// Puts what the canvas holds over what is drawn: where two lines cross, the brighter wins.
    fn flush(&mut self) {
        self.canvas.render(&mut self.layer, 0.0, 0.0);
        let below = self.out.data.chunks_exact_mut(4);
        for (under, over) in below.zip(self.layer.data.chunks_exact(4)) {
            if over[3] > under[3] {
                under.copy_from_slice(over);
            }
        }
        self.canvas.clear();
    }

    fn finish(mut self) {
        if self.canvas.strokes() > 0 {
            self.flush();
        }
    }
}

/// The part of the line from `a` to `b` that is in the box from `lo` to `hi`. An end inside it
/// is given back as it is, so that a line's pieces meet.
fn inside(a: Vec2, b: Vec2, lo: Vec2, hi: Vec2) -> Option<(Vec2, Vec2)> {
    let d = b - a;
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for (at, by, lo, hi) in [(a.x, d.x, lo.x, hi.x), (a.y, d.y, lo.y, hi.y)] {
        if by.abs() < 1e-12 {
            if at < lo || at > hi {
                return None;
            }
            continue;
        }
        let (one, two) = ((lo - at) / by, (hi - at) / by);
        from = from.max(one.min(two));
        to = to.min(one.max(two));
    }
    (from <= to).then(|| {
        (
            if from > 0.0 { a.lerp(b, from) } else { a },
            if to < 1.0 { a.lerp(b, to) } else { b },
        )
    })
}

/// Lights the pixel at `at` in the straight `color`, unless something brighter is there.
fn speck(out: &mut Rgba, at: Vec2, color: [f32; 4]) {
    let (x, y) = (at.x.floor(), at.y.floor());
    if x < 0.0 || y < 0.0 || x >= f64::from(out.width) || y >= f64::from(out.height) {
        return;
    }
    let i = (y as usize * out.width as usize + x as usize) * 4;
    let light = color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    if let Some(px) = out.data.get_mut(i..i + 4) {
        if light[3] > px[3] {
            px.copy_from_slice(&light);
        }
    }
}

#[cfg(test)]
#[path = "endless_tests.rs"]
mod tests;
