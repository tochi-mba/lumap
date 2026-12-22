//! Software renderer for [`RoomBreaker`]: soft-edged, glowing shapes over pure black.
//!
//! Every shape is drawn by how much of each pixel it covers, so edges are clean at any size,
//! and sizes follow the picture's height, so the score reads from across the room whether the
//! picture is 180 pixels tall or 540. Places are normalised stage coordinates and round things
//! are sized in stage heights (see `geom`): they are round whenever the picture has the stage's
//! own shape, which is what [`RoomBreaker::frame_size`] gives.
//!
//! What belongs to a surface (a bank's outline and bricks, a portal, a door) is drawn inside
//! that surface's quad and nowhere else. The quad is what the surface shows of this picture,
//! warped to fit it; anything of its art outside the quad would land unwarped on the wall
//! beside it.

use super::hud_font;
use super::tuning::landing_x;
use super::types::{Brick, SurfaceZone};
use super::{PowerKind, RoomBreaker, BALL_RADIUS, CAPSULE_RADIUS, PADDLE_HALF_H, PADDLE_Y};

const WHITE: [u8; 3] = [255, 255, 255];
const SIGNAL: [u8; 3] = [232, 111, 44];
const GOLD: [u8; 3] = [250, 204, 21];
const GREEN: [u8; 3] = [74, 222, 128];
const BLUE: [u8; 3] = [56, 189, 248];
const PINK: [u8; 3] = [244, 114, 182];

/// How far the dark plate behind a message reaches past its letters, in cells.
const PLATE: f32 = 2.0;

pub(super) type Quad = [[f32; 2]; 4];

/// Which way round a quad's corners go: 1 or -1.
pub(super) fn turn_of(quad: &Quad) -> f32 {
    let area: f32 = (0..4)
        .map(|i| quad[i][0] * quad[(i + 1) % 4][1] - quad[(i + 1) % 4][0] * quad[i][1])
        .sum();
    if area >= 0.0 {
        1.0
    } else {
        -1.0
    }
}

/// How far inside the convex `quad` (going round by `turn`) the point `p` is: negative when it
/// is outside.
pub(super) fn depth_in(quad: &Quad, turn: f32, p: [f32; 2]) -> f32 {
    let mut inside = f32::MAX;
    for i in 0..4 {
        let (a, b) = (quad[i], quad[(i + 1) % 4]);
        let edge = [b[0] - a[0], b[1] - a[1]];
        let len = edge[0].hypot(edge[1]);
        if len > 1e-6 {
            let side = edge[0] * (p[1] - a[1]) - edge[1] * (p[0] - a[0]);
            inside = inside.min(side * turn / len);
        }
    }
    inside
}

/// The pixels whose middles may lie within `pad` of `lo..hi`, kept inside `0..limit`.
fn span(lo: f32, hi: f32, pad: f32, limit: u32) -> std::ops::Range<i32> {
    let first = (lo - pad).floor().max(0.0) as i32;
    let last = (hi + pad).ceil().min(limit as f32) as i32;
    first..last.max(first)
}

/// The picture being drawn: RGBA bytes, opaque, starting black. Pixel `(x, y)` covers the
/// square from `(x, y)` to `(x + 1, y + 1)`.
pub(super) struct Canvas<'a> {
    buf: &'a mut [u8],
    pub(super) w: u32,
    pub(super) h: u32,
    /// The quad (in pixels, with its turn) that what is drawn is kept inside, if any.
    pub(super) clip: Option<(Quad, f32)>,
    /// What part of the picture's width words stay inside, 0 to 1: the whole of it, or one
    /// projector's for what is read ([`super::table::words_span`]).
    pub(super) span: [f32; 2],
    /// What was last pressed, for the words that name a button.
    pub(super) held: super::Held,
}

impl<'a> Canvas<'a> {
    /// `out` (`width * height * 4` RGBA bytes) cleared to opaque pure black, ready to draw
    /// on; `None` when it is too small for that size.
    pub(super) fn over_black(out: &'a mut [u8], width: u32, height: u32) -> Option<Self> {
        let w = width.max(1);
        let h = height.max(1);
        if out.len() < (w * h * 4) as usize {
            return None;
        }
        for px in out.chunks_exact_mut(4) {
            px.copy_from_slice(&[0, 0, 0, 255]);
        }
        Some(Self {
            buf: out,
            w,
            h,
            clip: None,
            span: [0.0, 1.0],
            held: super::Held::Keys,
        })
    }

    /// One pixel is this many times what it is on a 540 pixel tall picture.
    pub(super) fn unit(&self) -> f32 {
        self.h as f32 / 540.0
    }

    pub(super) fn at(&self, p: [f32; 2]) -> [f32; 2] {
        [p[0] * self.w as f32, p[1] * self.h as f32]
    }

    /// Keeps what is drawn from now on inside `quad`. A quad folded over itself has no inside
    /// to keep to, and nothing is kept in.
    pub(super) fn keep_to(&mut self, quad: Quad) {
        let turn = turn_of(&quad);
        let folded = (0..4).any(|i| {
            let (a, b, c) = (quad[i], quad[(i + 1) % 4], quad[(i + 2) % 4]);
            ((b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])) * turn < -1e-3
        });
        self.clip = (!folded).then_some((quad, turn));
    }

    /// Where pixel `(x, y)` is in the buffer and how much of it may be drawn (0 to 1), or
    /// nothing when it is off the picture or wholly outside the quad drawing is kept to.
    fn open(&self, x: i32, y: i32) -> Option<(usize, f32)> {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return None;
        }
        let share = self.clip.as_ref().map_or(1.0, |(quad, turn)| {
            (depth_in(quad, *turn, [x as f32 + 0.5, y as f32 + 0.5]) + 0.5).clamp(0.0, 1.0)
        });
        (share > 0.0).then(|| (((y as u32 * self.w + x as u32) * 4) as usize, share))
    }

    /// Lays `rgb` over a pixel that it covers by `cover` (0 to 1).
    fn blend(&mut self, x: i32, y: i32, rgb: [u8; 3], cover: f32) {
        if cover <= 0.0 {
            return;
        }
        if let Some((i, share)) = self.open(x, y) {
            let cover = cover.min(1.0) * share;
            for (c, value) in rgb.into_iter().enumerate() {
                let old = f32::from(self.buf[i + c]);
                self.buf[i + c] = (old + (f32::from(value) - old) * cover).round() as u8;
            }
        }
    }

    /// Adds `rgb` times `gain` to a pixel: light on light, for glows.
    fn light(&mut self, x: i32, y: i32, rgb: [u8; 3], gain: f32) {
        if gain <= 0.0 {
            return;
        }
        if let Some((i, share)) = self.open(x, y) {
            for (c, value) in rgb.into_iter().enumerate() {
                let sum = f32::from(self.buf[i + c]) + f32::from(value) * gain * share;
                self.buf[i + c] = sum.round().min(255.0) as u8;
            }
        }
    }

    /// Calls `draw` with every pixel near the ellipse at `c` with radii `r`, and how far out
    /// from its middle the pixel is: 0 there, 1 on its edge.
    fn around(
        &mut self,
        c: [f32; 2],
        r: [f32; 2],
        pad: f32,
        mut draw: impl FnMut(&mut Self, i32, i32, f32),
    ) {
        let r = [r[0].max(0.01), r[1].max(0.01)];
        for y in span(c[1] - r[1], c[1] + r[1], pad, self.h) {
            for x in span(c[0] - r[0], c[0] + r[0], pad, self.w) {
                let out = ((x as f32 + 0.5 - c[0]) / r[0]).hypot((y as f32 + 0.5 - c[1]) / r[1]);
                draw(self, x, y, out);
            }
        }
    }

    /// A filled ellipse with a soft edge.
    pub(super) fn disc(&mut self, c: [f32; 2], r: [f32; 2], rgb: [u8; 3], alpha: f32) {
        let least = r[0].min(r[1]);
        self.around(c, r, 1.0, |canvas, x, y, out| {
            let cover = ((1.0 - out) * least + 0.5).clamp(0.0, 1.0);
            canvas.blend(x, y, rgb, cover * alpha);
        });
    }

    /// Light that is brightest at `c` and gone at radii `r`.
    pub(super) fn glow(&mut self, c: [f32; 2], r: [f32; 2], rgb: [u8; 3], gain: f32) {
        self.around(c, r, 0.0, |canvas, x, y, out| {
            canvas.light(x, y, rgb, (1.0 - out).max(0.0).powi(2) * gain);
        });
    }

    /// The outline of an ellipse, `half` pixels either side of it.
    pub(super) fn ring(&mut self, c: [f32; 2], r: [f32; 2], half: f32, rgb: [u8; 3], alpha: f32) {
        let least = r[0].min(r[1]);
        self.around(c, r, half + 1.0, |canvas, x, y, out| {
            let off = (out - 1.0).abs() * least;
            canvas.blend(x, y, rgb, (half + 0.5 - off).clamp(0.0, 1.0) * alpha);
        });
    }

    /// A line from `a` to `b`, `half` pixels either side of it, with round ends.
    pub(super) fn line(&mut self, a: [f32; 2], b: [f32; 2], half: f32, rgb: [u8; 3], alpha: f32) {
        let edge = [b[0] - a[0], b[1] - a[1]];
        let len2 = (edge[0] * edge[0] + edge[1] * edge[1]).max(1e-6);
        for y in span(a[1].min(b[1]), a[1].max(b[1]), half + 1.0, self.h) {
            for x in span(a[0].min(b[0]), a[0].max(b[0]), half + 1.0, self.w) {
                let p = [x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]];
                let along = ((p[0] * edge[0] + p[1] * edge[1]) / len2).clamp(0.0, 1.0);
                let off = (p[0] - edge[0] * along).hypot(p[1] - edge[1] * along);
                self.blend(x, y, rgb, (half + 0.5 - off).clamp(0.0, 1.0) * alpha);
            }
        }
    }

    /// The four sides of a quad as lines.
    pub(super) fn outline(&mut self, quad: Quad, half: f32, rgb: [u8; 3], alpha: f32) {
        for i in 0..4 {
            self.line(quad[i], quad[(i + 1) % 4], half, rgb, alpha);
        }
    }

    /// A filled convex quad whose cover falls from full `feather` pixels inside its edge to
    /// nothing `feather` pixels outside: half a pixel for a clean edge, more for a halo.
    pub(super) fn quad(&mut self, quad: Quad, feather: f32, rgb: [u8; 3], alpha: f32) {
        let turn = turn_of(&quad);
        let xs = quad.map(|c| c[0]);
        let ys = quad.map(|c| c[1]);
        let low = |v: [f32; 4]| v.into_iter().fold(f32::MAX, f32::min);
        let high = |v: [f32; 4]| v.into_iter().fold(f32::MIN, f32::max);
        for y in span(low(ys), high(ys), feather, self.h) {
            for x in span(low(xs), high(xs), feather, self.w) {
                let inside = depth_in(&quad, turn, [x as f32 + 0.5, y as f32 + 0.5]);
                let cover = ((inside + feather) / (2.0 * feather)).clamp(0.0, 1.0);
                self.blend(x, y, rgb, cover * alpha);
            }
        }
    }

    /// `text` in the HUD letters ([`hud_font`]), each letter cell `scale` pixels, centred on
    /// `cx` (moved in from the sides of [`Self::span`], and smaller, if it would run off them)
    /// with its top at
    /// `top`. The cells of a letter are joined into round-ended strokes, so the words read as
    /// writing from across a room rather than as loose squares.
    pub(super) fn text(&mut self, cx: f32, top: f32, scale: i32, text: &str, rgb: [u8; 3]) {
        let text = self.held.words(text);
        let (letters, _) = hud_font::layout(&text);
        let (left, _, s) = self.placed(cx, scale, &text);
        let top = top.round();
        let half = 0.5 * s * 0.9;
        for (glyph, first, at) in letters {
            let x0 = left + (at - first) as f32 * s;
            let centre = |(row, col): (i32, i32)| {
                [x0 + (col as f32 + 0.5) * s, top + (row as f32 + 0.5) * s]
            };
            for (a, b) in hud_font::strokes(glyph) {
                self.line(centre(a), centre(b), half, rgb, 1.0);
            }
        }
    }

    /// `text` like [`Self::text`], on a dark plate: whatever was drawn there before, an
    /// outline, a lit surface or a player's ring, does not run through the letters.
    pub(super) fn told(&mut self, cx: f32, top: f32, scale: i32, text: &str, rgb: [u8; 3]) {
        let (left, wide, s) = self.placed(cx, scale, &self.held.words(text));
        let pad = PLATE * s;
        let [x0, x1] = [left - pad, left + wide + pad];
        let [y0, y1] = [top.round() - pad, top.round() + 7.0 * s + pad];
        self.clip = None;
        self.quad([[x0, y0], [x1, y0], [x1, y1], [x0, y1]], 0.5, [0; 3], 1.0);
        self.text(cx, top, scale, text, rgb);
    }

    /// Where `words` centred on `cx` begin, how wide they are, and the size of a cell, in
    /// pixels: moved in from the sides of [`Self::span`], and smaller, if they would run off.
    pub(super) fn placed(&self, cx: f32, scale: i32, words: &str) -> (f32, f32, f32) {
        let units = hud_font::layout(words).1;
        let [lo, hi] = self.span.map(|x| x * self.w as f32);
        let fits = ((hi - lo) / (units + 2) as f32) as i32;
        let s = scale.min(fits).max(1) as f32;
        let wide = units as f32 * s;
        let room = hi - lo - wide;
        let margin = 4.0 * s;
        let left = if room > 2.0 * margin {
            (cx - wide / 2.0)
                .clamp(lo + margin, hi - wide - margin)
                .round()
        } else {
            (lo + room / 2.0).round()
        };
        (left, wide, s)
    }
}

impl RoomBreaker {
    /// Renders the full game frame into `out` (`width * height * 4` RGBA8 bytes) over pure
    /// `#000000` black so unlit projector pixels never wash out the room.
    pub fn render_rgba(&self, width: u32, height: u32, out: &mut [u8]) {
        let Some(mut canvas) = Canvas::over_black(out, width, height) else {
            return;
        };
        let pulse = 0.5 + 0.5 * (self.clock * 4.5).sin();
        let door_unlocked = !self.bricks.iter().any(|b| b.alive);

        // Each surface's own art, kept inside the surface.
        self.draw_banks(&mut canvas);
        self.draw_portals(&mut canvas, pulse);
        self.draw_doors(&mut canvas, pulse, door_unlocked);
        // What flies and what is read, anywhere on the stage.
        canvas.clip = None;
        self.draw_ledges(&mut canvas);
        self.draw_pieces(&mut canvas);
        if self.tuning.landing_line {
            self.draw_landing(&mut canvas);
        }
        self.draw_balls(&mut canvas);
        self.draw_hud(&mut canvas, door_unlocked);
    }

    /// The radii in pixels of something round that is `radius` stage heights across the wall.
    fn round(&self, canvas: &Canvas<'_>, radius: f32) -> [f32; 2] {
        [
            (radius / self.aspect * canvas.w as f32).max(1.5),
            (radius * canvas.h as f32).max(1.5),
        ]
    }

    /// A surface's quad in the picture, with drawing kept to it from here on.
    fn enter(canvas: &mut Canvas<'_>, zone: &SurfaceZone) -> Quad {
        let quad = zone.corners.map(|c| canvas.at(c));
        canvas.keep_to(quad);
        quad
    }

    fn draw_banks(&self, canvas: &mut Canvas<'_>) {
        let unit = canvas.unit();
        for (n, bank) in self.banks.iter().enumerate() {
            let quad = Self::enter(canvas, bank);
            let boost = (bank.flash * 140.0) as u8;
            let col = [
                70u8.saturating_add(boost),
                110u8.saturating_add(boost),
                160u8.saturating_add(boost / 2),
            ];
            // Drawn on the surface's edge at twice the width it shows: the outer half falls
            // off the surface and is not drawn.
            canvas.outline(quad, (1.6 * unit).max(1.0), col, 0.82);
            for brick in self.bricks.iter().filter(|b| b.alive && b.bank_index == n) {
                Self::draw_brick(canvas, brick, unit);
            }
        }
    }

    fn draw_brick(canvas: &mut Canvas<'_>, brick: &Brick, unit: f32) {
        let quad = brick.quad.map(|c| canvas.at(c));
        canvas.quad(quad, (5.0 * unit).max(1.0), brick.color, 0.32);
        canvas.quad(quad, 0.5, brick.color, if brick.hp > 1 { 1.0 } else { 0.9 });
        // The top edge catches the light; an armoured brick is edged all round.
        canvas.line(quad[0], quad[1], (0.7 * unit).max(0.5), WHITE, 0.45);
        if brick.hp > 1 {
            canvas.outline(quad, (0.9 * unit).max(0.5), WHITE, 0.8);
        }
    }

    fn draw_portals(&self, canvas: &mut Canvas<'_>, pulse: f32) {
        let unit = canvas.unit();
        for (i, portal) in self.portals.iter().enumerate() {
            let base = if i.is_multiple_of(2) { BLUE } else { PINK };
            let quad = Self::enter(canvas, portal);
            canvas.outline(quad, (1.6 * unit).max(1.0), base, 0.7);
            let c = canvas.at(portal.centre());
            let r = self.round(canvas, self.mouth(portal));
            canvas.glow(c, r, base, 0.35 + 0.25 * pulse + 0.4 * portal.flash);
            canvas.ring(c, r, (1.6 * unit).max(0.8), base, 1.0);
            let inner = [r[0] * (0.45 + 0.2 * pulse), r[1] * (0.45 + 0.2 * pulse)];
            canvas.ring(c, inner, unit.max(0.6), WHITE, 0.86);
        }
    }

    fn draw_doors(&self, canvas: &mut Canvas<'_>, pulse: f32, door_unlocked: bool) {
        let unit = canvas.unit();
        for door in &self.doors {
            let col = if door_unlocked {
                [250, 204, 20 + (pulse * 120.0) as u8]
            } else {
                [148, 163, 184]
            };
            let quad = Self::enter(canvas, door);
            if door_unlocked {
                canvas.quad(quad, 7.0 * unit, col, 0.3);
            }
            canvas.outline(quad, (2.8 * unit).max(1.4), col, 0.9);
            let [cx, cy] = canvas.at(door.centre());
            let scale = hud_scale(canvas.h) / 2 + 1;
            let tag = if door_unlocked { "OPEN" } else { "LOCK" };
            canvas.text(cx, cy - 2.5 * scale as f32, scale, tag, col);
        }
    }

    /// The room's real ledges that a falling ball bounces on.
    fn draw_ledges(&self, canvas: &mut Canvas<'_>) {
        for ledge in &self.ledges {
            let [a, b] = ledge.map(|p| canvas.at(p));
            canvas.line(a, b, 1.6 * canvas.unit(), [94, 214, 196], 0.7);
        }
    }

    /// Capsules, sparks and the paddle.
    fn draw_pieces(&self, canvas: &mut Canvas<'_>) {
        let unit = canvas.unit();
        for c in &self.capsules {
            let col = match c.kind {
                PowerKind::Wide => GREEN,
                PowerKind::Multi => BLUE,
                PowerKind::Slow => GOLD,
            };
            let at = canvas.at([c.x, c.y]);
            let r = self.round(canvas, CAPSULE_RADIUS);
            canvas.glow(at, [r[0] * 2.2, r[1] * 2.2], col, 0.6);
            canvas.disc(at, r, col, 1.0);
        }
        for p in &self.particles {
            let fade = (p.life / p.max_life).clamp(0.0, 1.0);
            let r = (2.2 * unit).max(1.0);
            canvas.disc(canvas.at([p.x, p.y]), [r, r], p.color, fade);
        }
        let col = if self.wide_timer > 0.0 { GREEN } else { SIGNAL };
        let (left, right) = (
            self.paddle_x - self.paddle_w * 0.5,
            self.paddle_x + self.paddle_w * 0.5,
        );
        let (top, bottom) = (PADDLE_Y - PADDLE_HALF_H, PADDLE_Y + PADDLE_HALF_H);
        let quad =
            [[left, top], [right, top], [right, bottom], [left, bottom]].map(|c| canvas.at(c));
        canvas.quad(quad, (6.0 * unit).max(1.0), col, 0.35);
        canvas.quad(quad, 0.5, col, 1.0);
        canvas.outline(quad, (0.8 * unit).max(0.5), WHITE, 0.85);
    }

    /// A faint line from each falling ball to where it will cross the paddle's row, and a
    /// faint ring there (Chill's aim help). A ball that will bounce off a side wall first gets
    /// the ring alone.
    fn draw_landing(&self, canvas: &mut Canvas<'_>) {
        let unit = canvas.unit();
        let row = PADDLE_Y - PADDLE_HALF_H - BALL_RADIUS;
        let r = self.round(canvas, BALL_RADIUS * 1.4);
        for b in self.balls.iter().filter(|b| !b.stuck) {
            let Some(x) = landing_x(b.x, b.y, b.vx, b.vy, self.aspect) else {
                continue;
            };
            let at = canvas.at([x, row]);
            let straight = (b.x + b.vx * (row - b.y) / b.vy / self.aspect - x).abs() < 1e-4;
            if straight {
                canvas.line(
                    canvas.at([b.x, b.y]),
                    at,
                    (0.6 * unit).max(0.5),
                    WHITE,
                    0.14,
                );
            }
            canvas.ring(at, r, (0.8 * unit).max(0.5), WHITE, 0.4);
        }
    }

    fn draw_balls(&self, canvas: &mut Canvas<'_>) {
        let r = self.round(canvas, BALL_RADIUS);
        for b in &self.balls {
            for (i, &(x, y)) in b.trail[..b.trail_len].iter().enumerate() {
                let fade = 1.0 - i as f32 * 0.14;
                let at = canvas.at([x, y]);
                canvas.disc(at, [r[0] * fade, r[1] * fade], SIGNAL, 0.55 * fade);
            }
            let at = canvas.at([b.x, b.y]);
            canvas.glow(at, [r[0] * 2.6, r[1] * 2.6], SIGNAL, 0.7);
            canvas.disc(at, r, WHITE, 1.0);
        }
    }

    /// The score along the top and whatever the player has to be told, written in front of
    /// where the player is.
    fn draw_hud(&self, canvas: &mut Canvas<'_>, door_unlocked: bool) {
        canvas.span = super::table::words_span(&self.kit);
        canvas.held = self.held;
        let scale = hud_scale(canvas.h);
        let line = 10.0 * scale as f32;
        let cx = self.home_x() * canvas.w as f32;
        let top = 0.03 * canvas.h as f32;
        let hud = format!(
            "SCORE {}   WAVE {}   LIVES {}",
            self.score, self.wave, self.lives
        );
        canvas.text(cx, top, scale, &hud, [236, 240, 245]);
        if self.game_over {
            canvas.span = super::table::middle_span(&self.kit);
            let middle = 0.5 * canvas.h as f32 - 3.5 * scale as f32;
            canvas.told(cx, middle, scale, "GAME OVER - PRESS SPACE", SIGNAL);
        } else if self.balls.iter().any(|b| b.stuck) {
            let above = (PADDLE_Y - 0.08) * canvas.h as f32 - 3.5 * scale as f32;
            canvas.text(cx, above, scale, "SPACE TO LAUNCH", GOLD);
        } else if door_unlocked && !self.doors.is_empty() {
            canvas.told(cx, top + line, scale, "DOOR UNLOCKED - HIT DOOR", GOLD);
        }
    }
}

/// How many pixels each cell of a letter is on a picture `height` tall: letters seven cells,
/// 35 pixels high at 540, to be read from across the room; never under two pixels a cell.
pub(super) fn hud_scale(height: u32) -> i32 {
    ((height as f32 / 108.0).round() as i32).max(2)
}
