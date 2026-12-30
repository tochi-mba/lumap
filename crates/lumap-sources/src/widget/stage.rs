//! Painting a widget so that what did not change is not painted again.
//!
//! A widget draws itself whole, each time, onto a [`Scene`]: a list of shapes, words and photos.
//! The [`Stage`] holds the last scene it painted, finds what is different, and paints the
//! squares of the picture that touches and nothing else. A still widget costs the making of
//! its list; one whose hand moves costs the hand. Nobody has to say what is still.

use super::files::Photo;
use super::motion::mark_of;
use crate::status::canvas::{self, Canvas, Ink, TextMask, Tiles, Writing, TILE};
use crate::Frame;
use ab_glyph::FontRef;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// How long the short side of every scene is, in the units a widget draws in, however many
/// pixels it ends up with.
pub const SHORT: f32 = 288.0;

/// The distance from a place to a shape's edge, both in pixels.
type Distance = Arc<dyn Fn(f32, f32) -> f32 + Send + Sync>;

/// One thing in a scene. Its numbers are pixels.
enum What {
    Disc([f32; 3]),
    Ring([f32; 4]),
    Arc([f32; 6]),
    Line([f32; 5]),
    Rounded([f32; 5]),
    Outline([f32; 6]),
    Polygon(Vec<(f32, f32)>),
    Shape([f32; 4], Distance),
    Text(String, Writing),
    Photo([f32; 6], Photo),
}

struct Op {
    /// The same for two things that light the same pixels the same.
    id: u64,
    /// For words, the same for two that differ in colour and strength alone.
    mask: u64,
    what: What,
    ink: Ink,
}

/// What a widget draws on. Its methods are the canvas's, in units of [`SHORT`] to the short side,
/// so a widget never asks how many pixels it has. Light adds, so the order does not matter.
pub struct Scene {
    ops: Vec<Op>,
    scale: f32,
}

/// The bits of `v`, to tell numbers apart by.
fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|v| v.to_bits()).collect()
}

fn ink_bits(ink: Ink) -> [u32; 6] {
    [
        ink.color[0].to_bits(),
        ink.color[1].to_bits(),
        ink.color[2].to_bits(),
        ink.alpha.to_bits(),
        ink.glow.to_bits(),
        ink.reach.to_bits(),
    ]
}

impl Scene {
    /// An empty scene for a picture `width` by `height` pixels.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            ops: Vec::new(),
            scale: width.min(height).max(1) as f32 / SHORT,
        }
    }

    fn add(&mut self, tag: u8, numbers: &[f32], what: What, ink: Ink) {
        let ink = Ink {
            reach: ink.reach * self.scale,
            ..ink
        };
        if ink.alpha <= 0.0 {
            return;
        }
        self.ops.push(Op {
            id: mark_of(&(tag, bits(numbers), ink_bits(ink))),
            mask: 0,
            what,
            ink,
        });
    }

    /// A filled circle.
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, ink: Ink) {
        let v = [cx, cy, r].map(|v| v * self.scale);
        self.add(0, &v, What::Disc(v), ink);
    }

    /// A circle's outline, `width` thick.
    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, width: f32, ink: Ink) {
        let v = [cx, cy, r, width].map(|v| v * self.scale);
        self.add(1, &v, What::Ring(v), ink);
    }

    /// An arc `width` thick with round ends, from angle `from` (radians, clockwise from the
    /// right) through `sweep`.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, width: f32, from: f32, sweep: f32, ink: Ink) {
        if sweep <= 0.0 {
            return;
        }
        let s = self.scale;
        let v = [cx * s, cy * s, r * s, width * s, from, sweep];
        self.add(2, &v, What::Arc(v), ink);
    }

    /// A line `width` thick with round ends.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, ink: Ink) {
        let v = [a.0, a.1, b.0, b.1, width].map(|v| v * self.scale);
        self.add(3, &v, What::Line(v), ink);
    }

    /// A filled rounded box: its middle, half its size, its corners' radius.
    pub fn rounded(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, r: f32, ink: Ink) {
        let v = [cx, cy, hw, hh, r].map(|v| v * self.scale);
        self.add(4, &v, What::Rounded(v), ink);
    }

    /// A rounded box's outline, `width` thick.
    #[allow(clippy::too_many_arguments)]
    pub fn rounded_outline(
        &mut self,
        cx: f32,
        cy: f32,
        hw: f32,
        hh: f32,
        r: f32,
        width: f32,
        ink: Ink,
    ) {
        let v = [cx, cy, hw, hh, r, width].map(|v| v * self.scale);
        self.add(5, &v, What::Outline(v), ink);
    }

    /// A filled polygon.
    pub fn polygon(&mut self, points: &[(f32, f32)], ink: Ink) {
        let s = self.scale;
        let points: Vec<(f32, f32)> = points.iter().map(|p| (p.0 * s, p.1 * s)).collect();
        let flat: Vec<f32> = points.iter().flat_map(|p| [p.0, p.1]).collect();
        self.add(6, &flat, What::Polygon(points), ink);
    }

    /// Any other shape: the light where `distance` (in units, negative inside) says. It is
    /// painted again when `key`, its box or its ink changes, so `key` holds every number
    /// `distance` depends on.
    pub fn shape(
        &mut self,
        key: &[f32],
        bounds: [f32; 4],
        ink: Ink,
        distance: impl Fn(f32, f32) -> f32 + Send + Sync + 'static,
    ) {
        let bounds = bounds.map(|v| v * self.scale);
        let numbers: Vec<f32> = key.iter().chain(&bounds).copied().collect();
        let s = self.scale;
        let distance = move |x: f32, y: f32| distance(x / s, y / s) * s;
        self.add(7, &numbers, What::Shape(bounds, Arc::new(distance)), ink);
    }

    /// Words: their capitals' middle at `y`, their start, middle or end at `x` as `align` is 0,
    /// 0.5 or 1, their letters `track` ems further apart than usual.
    pub fn text(
        &mut self,
        text: &str,
        (x, y): (f32, f32),
        size: f32,
        align: f32,
        track: f32,
        ink: Ink,
    ) {
        if text.trim().is_empty() {
            return;
        }
        let s = self.scale;
        let how = Writing {
            at: (x * s, y * s),
            size: size * s,
            align,
            track,
        };
        self.add(8, &[], What::Text(text.to_string(), how), ink);
        if let Some(op) = self.ops.last_mut().filter(|op| op.mask == 0) {
            if let What::Text(..) = op.what {
                let place = bits(&[
                    how.at.0,
                    how.at.1,
                    how.size,
                    align,
                    track,
                    op.ink.glow,
                    op.ink.reach,
                ]);
                op.mask = mark_of(&(text, place)).max(1);
                op.id = mark_of(&(op.id, op.mask));
            }
        }
    }

    /// A photo filling the box round `(cx, cy)`, `hw` by `hh` to its sides, with corners rounded
    /// by `r`, at `gain` of its brightness.
    pub fn photo(
        &mut self,
        (cx, cy): (f32, f32),
        (hw, hh): (f32, f32),
        r: f32,
        photo: &Photo,
        gain: f32,
    ) {
        if gain <= 0.0 {
            return;
        }
        let s = self.scale;
        let v = [cx * s, cy * s, hw * s, hh * s, r * s, gain];
        self.add(
            9,
            &v,
            What::Photo(v, Arc::clone(photo)),
            Ink::new([1.0; 3], gain),
        );
        if let Some(op) = self.ops.last_mut() {
            // The scene holds the photo, so no other can take its place in memory meanwhile.
            op.id = mark_of(&(op.id, Arc::as_ptr(photo) as usize));
        }
    }

    /// Every text item placed in this scene and its pixel height (for tests).
    #[cfg(test)]
    pub(crate) fn text_sizes(&self) -> Vec<(String, f32)> {
        self.ops
            .iter()
            .filter_map(|op| match &op.what {
                What::Text(s, how) => Some((s.clone(), how.size)),
                _ => None,
            })
            .collect()
    }
}

/// How far a point is from an op's edge, in pixels, for the ops whose distance is a true one.
fn distance(what: &What, x: f32, y: f32) -> Option<f32> {
    Some(match what {
        What::Disc([cx, cy, r]) => canvas::circle(x, y, *cx, *cy, *r),
        What::Ring([cx, cy, r, w]) => canvas::circle(x, y, *cx, *cy, *r).abs() - w / 2.0,
        What::Arc([cx, cy, r, w, from, sweep]) => {
            canvas::arc(x, y, *cx, *cy, *r, *from, *sweep) - w / 2.0
        }
        What::Line([ax, ay, bx, by, w]) => canvas::segment(x, y, (*ax, *ay), (*bx, *by)) - w / 2.0,
        What::Rounded([cx, cy, hw, hh, r]) => canvas::rounded_box(x, y, *cx, *cy, *hw, *hh, *r),
        What::Outline([cx, cy, hw, hh, r, w]) => {
            canvas::rounded_box(x, y, *cx, *cy, *hw, *hh, *r).abs() - w / 2.0
        }
        What::Polygon(points) => canvas::polygon(x, y, points),
        What::Shape(..) | What::Text(..) | What::Photo(..) => return None,
    })
}

impl Op {
    /// The box it stays inside, in pixels, without its halo.
    fn bounds(&self) -> [f32; 4] {
        let around = |cx: f32, cy: f32, w: f32, h: f32| [cx - w, cy - h, cx + w, cy + h];
        match &self.what {
            What::Disc([cx, cy, r]) => around(*cx, *cy, *r, *r),
            What::Ring([cx, cy, r, w]) | What::Arc([cx, cy, r, w, ..]) => {
                around(*cx, *cy, r + w, r + w)
            }
            What::Line([ax, ay, bx, by, w]) => [
                ax.min(*bx) - w,
                ay.min(*by) - w,
                ax.max(*bx) + w,
                ay.max(*by) + w,
            ],
            What::Rounded([cx, cy, hw, hh, _]) | What::Photo([cx, cy, hw, hh, ..], _) => {
                around(*cx, *cy, *hw, *hh)
            }
            What::Outline([cx, cy, hw, hh, _, w]) => around(*cx, *cy, hw + w, hh + w),
            What::Polygon(points) => points
                .iter()
                .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| {
                    [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]
                }),
            What::Shape(bounds, _) => *bounds,
            What::Text(..) => [0.0; 4],
        }
    }

    /// Marks the tiles it lights anything in.
    fn mark(&self, tiles: &mut Tiles, (w, h): (u32, u32), masks: &HashMap<u64, TextMask>) {
        if let What::Text(..) = self.what {
            if let Some(mask) = masks.get(&self.mask) {
                tiles.mark(mask.pixels(w, h));
            }
            return;
        }
        let reach = if self.ink.glow > 0.0 {
            self.ink.reach
        } else {
            0.0
        } + 2.0;
        let b = self.bounds();
        let clip = |v: f32, hi: u32| (v.max(0.0) as u32).min(hi);
        let pixels = [
            clip(b[0] - reach, w),
            clip(b[1] - reach, h),
            clip(b[2] + reach + 1.0, w),
            clip(b[3] + reach + 1.0, h),
        ];
        if pixels[0] >= pixels[2] || pixels[1] >= pixels[3] {
            return;
        }
        let [tx0, ty0, tx1, ty1] = tiles.span(pixels);
        let half = TILE as f32 / 2.0;
        for ty in ty0..ty1 {
            for tx in tx0..tx1 {
                let (x, y) = ((tx * TILE) as f32 + half, (ty * TILE) as f32 + half);
                // From a tile's middle to its corner is under 23 pixels.
                if distance(&self.what, x, y).is_none_or(|d| d <= 23.0 + reach) {
                    tiles.set(tx, ty);
                }
            }
        }
    }

    fn paint(&self, c: &mut Canvas, masks: &HashMap<u64, TextMask>) {
        let ink = self.ink;
        match &self.what {
            What::Disc([cx, cy, r]) => c.disc(*cx, *cy, *r, ink),
            What::Ring([cx, cy, r, w]) => c.ring(*cx, *cy, *r, *w, ink),
            What::Arc([cx, cy, r, w, from, sweep]) => {
                c.arc(*cx, *cy, *r, *w, *from, *sweep, ink);
            }
            What::Line([ax, ay, bx, by, w]) => c.line((*ax, *ay), (*bx, *by), *w, ink),
            What::Rounded([cx, cy, hw, hh, r]) => c.rounded(*cx, *cy, *hw, *hh, *r, ink),
            What::Outline([cx, cy, hw, hh, r, w]) => {
                c.rounded_outline(*cx, *cy, *hw, *hh, *r, *w, ink);
            }
            What::Polygon(points) => c.polygon(points, ink),
            What::Shape(bounds, distance) => c.shape(*bounds, ink, |x, y| distance(x, y)),
            What::Text(..) => {
                if let Some(mask) = masks.get(&self.mask) {
                    c.add_text(mask, ink);
                }
            }
            What::Photo([cx, cy, hw, hh, r, gain], photo) => {
                let (w, h, ref rgba) = **photo;
                c.blit_rounded_rgb((*cx, *cy), (*hw, *hh), *r, (w, h), rgba, *gain);
            }
        }
    }
}

/// The part of an arc between two sweeps: all that changes when a ring fills or empties.
fn turned(a: &Op, b: &Op) -> Option<Op> {
    let (What::Arc(p), What::Arc(q)) = (&a.what, &b.what) else {
        return None;
    };
    if p[..5] != q[..5] || a.ink != b.ink {
        return None;
    }
    let mut v = *p;
    v[4] += p[5].min(q[5]) - 0.001;
    v[5] = (p[5] - q[5]).abs() + 0.002;
    Some(Op {
        id: 0,
        mask: 0,
        what: What::Arc(v),
        ink: a.ink,
    })
}

/// A picture handed out before, and the tiles of it that have changed since.
struct Held {
    frame: Arc<Frame>,
    behind: Tiles,
}

/// Paints scenes one after another, each from what the last one left.
pub struct Stage {
    canvas: Canvas,
    ops: Vec<Op>,
    masks: HashMap<u64, TextMask>,
    held: Vec<Held>,
    shown: Option<Arc<Frame>>,
    peak: f32,
    shift: (i32, i32),
    painted: usize,
}

impl Default for Stage {
    fn default() -> Self {
        Self {
            canvas: Canvas::new(1, 1),
            ops: Vec::new(),
            masks: HashMap::new(),
            held: Vec::new(),
            shown: None,
            peak: 0.0,
            shift: (0, 0),
            painted: 0,
        }
    }
}

/// The most pictures held to be painted on again. The show keeps one or two for a moment.
const HELD: usize = 4;

impl Stage {
    /// Paints `scene` in a picture `width` by `height`, its light squeezed under `peak`, the
    /// whole moved `shift` pixels right and down. The very same picture comes back when nothing
    /// in it is different, so nothing is sent to the graphics card again.
    pub fn paint(
        &mut self,
        scene: Scene,
        (width, height): (u32, u32),
        font: Option<&FontRef<'_>>,
        peak: f32,
        shift: (i32, i32),
    ) -> Arc<Frame> {
        if self.shown.is_none() || (self.canvas.width, self.canvas.height) != (width, height) {
            self.canvas = Canvas::new(width, height);
            self.ops.clear();
            self.masks.clear();
            self.held.clear();
            self.shown = None;
        }
        let dirty = self.compare(&scene, font);
        self.ops = scene.ops;
        let kept: HashSet<u64> = self.ops.iter().map(|op| op.mask).collect();
        self.masks.retain(|k, _| kept.contains(k));
        self.painted = dirty.count();
        if self.painted > 0 {
            self.canvas.darken(&dirty);
            self.canvas.keep_to(Some(dirty.clone()));
            for op in &self.ops {
                op.paint(&mut self.canvas, &self.masks);
            }
            self.canvas.keep_to(None);
        }
        let moved = self.peak.to_bits() != peak.to_bits() || self.shift != shift;
        self.peak = peak;
        self.shift = shift;
        if let Some(shown) = self.shown.as_ref().filter(|_| !moved && self.painted == 0) {
            return Arc::clone(shown);
        }
        for h in &mut self.held {
            if moved {
                h.behind.fill();
            } else {
                h.behind.join(&dirty);
            }
        }
        let frame = self.develop();
        self.shown = Some(Arc::clone(&frame));
        frame
    }

    /// How many tiles the last picture painted again (0: none, the same picture).
    #[must_use]
    pub fn painted(&self) -> usize {
        self.painted
    }

    /// The tiles where `scene` differs from the one painted last, the masks of its new words
    /// made on the way.
    fn compare(&mut self, scene: &Scene, font: Option<&FontRef<'_>>) -> Tiles {
        let size = (self.canvas.width, self.canvas.height);
        let mut dirty = Tiles::new(size.0, size.1);
        let sorted = |ops: &[Op]| {
            let mut v: Vec<(u64, usize)> = ops.iter().map(|op| op.id).zip(0..).collect();
            v.sort_unstable();
            v
        };
        let (was, now) = (sorted(&self.ops), sorted(&scene.ops));
        let (mut gone, mut come) = (Vec::new(), Vec::new());
        let (mut i, mut j) = (0, 0);
        while i < was.len() || j < now.len() {
            match (was.get(i), now.get(j)) {
                (Some(a), Some(b)) if a.0 == b.0 => {
                    i += 1;
                    j += 1;
                }
                (Some(a), b) if b.is_none_or(|b| a.0 < b.0) => {
                    gone.push(a.1);
                    i += 1;
                }
                (_, Some(b)) => {
                    come.push(b.1);
                    j += 1;
                }
                _ => break,
            }
        }
        for &n in &come {
            let op = &scene.ops[n];
            if let (What::Text(text, how), Some(font)) = (&op.what, font) {
                self.masks
                    .entry(op.mask)
                    .or_insert_with(|| TextMask::of(font, text, how, op.ink));
            }
        }
        gone.retain(|&g| {
            let a = &self.ops[g];
            let pair = come
                .iter()
                .position(|&n| turned(a, &scene.ops[n]).is_some());
            let Some(n) = pair else { return true };
            if let Some(part) = turned(a, &scene.ops[come.swap_remove(n)]) {
                part.mark(&mut dirty, size, &self.masks);
            }
            false
        });
        for g in gone {
            self.ops[g].mark(&mut dirty, size, &self.masks);
        }
        for n in come {
            scene.ops[n].mark(&mut dirty, size, &self.masks);
        }
        dirty
    }

    /// The canvas as a picture: one held from before, brought up to date, when nobody has it any
    /// more, else a new one.
    fn develop(&mut self) -> Arc<Frame> {
        let free = self
            .held
            .iter_mut()
            .position(|h| Arc::get_mut(&mut h.frame).is_some());
        let mut held = if let Some(i) = free {
            self.held.swap_remove(i)
        } else {
            if self.held.len() >= HELD {
                self.held.remove(0);
            }
            let (width, height) = (self.canvas.width, self.canvas.height);
            let mut behind = Tiles::new(width, height);
            behind.fill();
            Held {
                frame: Arc::new(Frame {
                    width,
                    height,
                    rgba: vec![0; width as usize * height as usize * 4],
                }),
                behind,
            }
        };
        if let Some(frame) = Arc::get_mut(&mut held.frame) {
            if held.behind.count() * 2 > held.behind.total() {
                // Mostly out of date: dark first, and then only what is lit.
                frame.rgba.fill(0);
                self.canvas.write_tiles_into(
                    self.peak,
                    self.canvas.touched(),
                    self.shift,
                    &mut frame.rgba,
                );
            } else {
                self.canvas
                    .write_tiles_into(self.peak, &held.behind, self.shift, &mut frame.rgba);
            }
        }
        held.behind.clear();
        let frame = Arc::clone(&held.frame);
        self.held.push(held);
        frame
    }
}
