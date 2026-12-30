//! The banks people put in the water's way: strokes of light a hand draws on the wall, each in
//! the colour of whoever drew it.
//!
//! A hand is a lamp whose trigger is held (a controller that points, a phone that aims, the
//! Practice wall's light). It draws while it moves. A press that begins on a bank takes that
//! bank away instead, wherever the hand goes until it lets go; one that begins at a stroke's
//! end carries that stroke on. A stroke left alone crumbles from where it was begun, and one
//! that two people's banks hold together stands twice as long. A lamp that only stands in the
//! room is a round stone the water parts at, wider for a moment when its trigger is pulled.

use super::water::Water;
use super::{CELL, HIGH};
use crate::room_fx::{Lamp, Lamps, MAX_LAMPS};

/// The most pieces of bank on the wall; past it the oldest go.
pub(super) const PIECES: usize = 360;
/// How far a hand moves before it lays the next piece, in units, and the most it can have
/// jumped and still be drawing one line.
const APART: f32 = 6.0;
const JUMP: f32 = 110.0;
/// Half a bank's thickness, in units, and the room a drop keeps from it.
pub(super) const THICK: f32 = 4.2;
const KEEP: f32 = 1.4;
/// How long a piece stands, in seconds, how long two people's stand, and how long one takes to
/// crumble.
const STANDS: f32 = 26.0;
const TOGETHER: f32 = 52.0;
pub(super) const CRUMBLES: f32 = 1.6;
/// How near a press has to begin to a bank to take it away, to a stroke's end to carry it on,
/// and how wide a hand washes.
const ON_IT: f32 = 9.0;
const AT_END: f32 = 13.0;
const WASHES: f32 = 15.0;
/// How near two people's pieces are to hold each other.
const HOLDS: f32 = 13.0;
/// The size of a standing lamp's stone, in units, and what a pulled trigger adds.
pub(super) const STONE: f32 = 11.0;
const SWELLS: f32 = 16.0;
/// A trigger held this far draws.
const HELD: f32 = 0.3;
/// No piece here.
const NONE: u16 = u16::MAX;

/// One piece of a bank: a short thick line from the piece before it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Piece {
    pub(super) from: [f32; 2],
    pub(super) to: [f32; 2],
    pub(super) rgb: [f32; 3],
    /// How long it still stands, in seconds.
    pub(super) left: f32,
    /// Two people's banks meet here.
    pub(super) shared: bool,
    /// How hard the water runs against it, dying away.
    pub(super) pressed: f32,
    who: u8,
    stroke: u32,
}

impl Piece {
    /// How whole it is: 1, and less while it crumbles.
    pub(super) fn whole(&self) -> f32 {
        (self.left / CRUMBLES).clamp(0.0, 1.0)
    }

    /// The way from its middle line to `p`, and how far.
    fn off(&self, p: [f32; 2]) -> ([f32; 2], f32) {
        let along = [self.to[0] - self.from[0], self.to[1] - self.from[1]];
        let long2 = along[0] * along[0] + along[1] * along[1];
        let d = [p[0] - self.from[0], p[1] - self.from[1]];
        let t = if long2 > 1e-6 {
            ((d[0] * along[0] + d[1] * along[1]) / long2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let e = [d[0] - along[0] * t, d[1] - along[1] * t];
        (e, e[0].hypot(e[1]))
    }
}

/// What the hand of one lamp is doing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hand {
    /// Not there, or not held.
    Up,
    /// Drawing stroke `stroke`; its last piece ended here.
    Draws { stroke: u32, at: [f32; 2] },
    /// Taking banks away.
    Washes,
}

/// A lamp that stands in the water, and how wide its stone is now.
#[derive(Debug, Clone, Copy)]
pub(super) struct Boulder {
    pub(super) at: [f32; 2],
    pub(super) wide: f32,
    pub(super) rgb: [f32; 3],
    number: u8,
}

/// Every bank, every stone and every hand.
#[derive(Debug, Clone)]
pub(super) struct Banks {
    pub(super) pieces: Vec<Piece>,
    pub(super) boulders: Vec<Boulder>,
    hands: [Hand; 256],
    pub(super) strokes: u32,
    cols: usize,
    /// The nearest piece to each cell, and how far it is: worked out anew every frame.
    near: Vec<(f32, u16)>,
    /// How hard the water pushed on each lamp's banks since it was last asked.
    pushed: [f32; MAX_LAMPS],
}

/// The lamp's hue at full strength, so a dim light bar still draws a bank that shows; a lamp
/// with no colour draws in white.
fn bright(rgb: [f32; 3]) -> [f32; 3] {
    let most = rgb.iter().copied().fold(0.0f32, f32::max);
    if most > 0.02 {
        rgb.map(|c| (c / most).clamp(0.0, 1.0))
    } else {
        [1.0; 3]
    }
}

impl Banks {
    pub(super) fn new(cols: usize, rows: usize) -> Self {
        Self {
            pieces: Vec::with_capacity(PIECES),
            boulders: Vec::with_capacity(MAX_LAMPS),
            hands: [Hand::Up; 256],
            strokes: 0,
            cols,
            near: vec![(f32::INFINITY, NONE); cols * rows],
            pushed: [0.0; MAX_LAMPS],
        }
    }

    /// Whether anybody's bank stands or somebody draws.
    pub(super) fn played(&self) -> bool {
        !self.pieces.is_empty() || self.hands.iter().any(|h| *h != Hand::Up)
    }

    /// Moves every hand and every bank on by `dt` seconds; `lamps` stand in pixels, `unit` of
    /// them to a unit.
    pub(super) fn step(&mut self, lamps: &Lamps, unit: f32, dt: f32) {
        for p in &mut self.pieces {
            p.left -= dt;
            p.pressed *= (-dt / 0.3).exp();
        }
        self.pieces.retain(|p| p.left > 0.0);
        self.boulders.clear();
        let mut there = [false; 256];
        for lamp in lamps.iter() {
            let at = [lamp.pos[0] / unit, lamp.pos[1] / unit];
            let number = usize::from(lamp.number);
            if lamp.held > HELD {
                there[number] = true;
                self.hand(lamp, at);
            } else {
                self.boulders.push(Boulder {
                    at,
                    wide: STONE + SWELLS * lamp.trigger.clamp(0.0, 1.0),
                    rgb: bright(lamp.rgb),
                    number: lamp.number,
                });
            }
        }
        for (hand, there) in self.hands.iter_mut().zip(there) {
            if !there {
                *hand = Hand::Up;
            }
        }
        self.lay_out();
    }

    /// One held lamp at `at`.
    fn hand(&mut self, lamp: &Lamp, at: [f32; 2]) {
        let who = usize::from(lamp.number);
        match self.hands[who] {
            Hand::Up => {
                let hand = self.press(at);
                self.hands[who] = hand;
                if let Hand::Draws { stroke, at: end } = hand {
                    self.lay(lamp, stroke, end, at);
                    self.hands[who] = Hand::Draws { stroke, at };
                }
            }
            Hand::Draws { stroke, at: last } => {
                let far = (at[0] - last[0]).hypot(at[1] - last[1]);
                if far > JUMP {
                    self.strokes = self.strokes.wrapping_add(1);
                    let stroke = self.strokes;
                    self.lay(lamp, stroke, at, at);
                    self.hands[who] = Hand::Draws { stroke, at };
                } else if far >= APART {
                    self.lay(lamp, stroke, last, at);
                    self.hands[who] = Hand::Draws { stroke, at };
                }
            }
            Hand::Washes => {}
        }
        if self.hands[who] == Hand::Washes {
            for p in &mut self.pieces {
                if p.off(at).1 < WASHES {
                    p.left = p.left.min(CRUMBLES * 0.5);
                }
            }
        }
    }

    /// What a press that begins at `at` does.
    fn press(&mut self, at: [f32; 2]) -> Hand {
        // Only whole pieces count: what already crumbles is gone.
        let whole = |p: &&Piece| p.left > CRUMBLES;
        let far = |p: &Piece| (p.to[0] - at[0]).hypot(p.to[1] - at[1]);
        let mut end: Option<(f32, u32, [f32; 2])> = None;
        for (i, p) in self.pieces.iter().enumerate().filter(|(_, p)| whole(p)) {
            let last = !self.pieces[i + 1..].iter().any(|q| q.stroke == p.stroke);
            let d = far(p);
            if last && d < AT_END && end.is_none_or(|(best, ..)| d < best) {
                end = Some((d, p.stroke, p.to));
            }
        }
        if let Some((_, stroke, at)) = end {
            return Hand::Draws { stroke, at };
        }
        if self
            .pieces
            .iter()
            .filter(whole)
            .any(|p| p.off(at).1 < ON_IT)
        {
            return Hand::Washes;
        }
        self.strokes = self.strokes.wrapping_add(1);
        Hand::Draws {
            stroke: self.strokes,
            at,
        }
    }

    /// Lays a piece from `from` to `to`, and lets other people's near it hold it.
    fn lay(&mut self, lamp: &Lamp, stroke: u32, from: [f32; 2], to: [f32; 2]) {
        let mut shared = false;
        for p in self.pieces.iter_mut().filter(|p| p.who != lamp.number) {
            if p.off(to).1 < HOLDS && p.left > CRUMBLES {
                p.shared = true;
                shared = true;
            }
        }
        if shared {
            // Both whole banks stand longer, not only where they touch.
            let (mine, near) = (stroke, |p: &Piece| p.off(to).1 < HOLDS);
            let theirs = self.pieces.iter().find(|p| p.stroke != mine && near(p));
            let theirs = theirs.map(|p| p.stroke);
            for p in &mut self.pieces {
                if p.stroke == mine || Some(p.stroke) == theirs {
                    p.left = p.left.max(TOGETHER);
                }
            }
        }
        if self.pieces.len() == PIECES {
            self.pieces.remove(0);
        }
        self.pieces.push(Piece {
            from,
            to,
            rgb: bright(lamp.rgb),
            left: if shared { TOGETHER } else { STANDS },
            shared,
            pressed: 0.0,
            who: lamp.number,
            stroke,
        });
    }

    /// Works out which piece is nearest each cell near one.
    fn lay_out(&mut self) {
        self.near.fill((f32::INFINITY, NONE));
        let rows = self.near.len() / self.cols.max(1);
        let reach = THICK + 5.0;
        let cell = |v: f32, n: usize| ((v / CELL).max(0.0) as usize).min(n);
        for (i, p) in self.pieces.iter().enumerate() {
            let x0 = cell(p.from[0].min(p.to[0]) - reach, self.cols);
            let x1 = cell(p.from[0].max(p.to[0]) + reach + CELL, self.cols);
            let y0 = cell(p.from[1].min(p.to[1]) - reach, rows);
            let y1 = cell(p.from[1].max(p.to[1]) + reach + CELL, rows);
            for y in y0..y1 {
                for x in x0..x1 {
                    let at = [(x as f32 + 0.5) * CELL, (y as f32 + 0.5) * CELL];
                    let far = p.off(at).1;
                    let kept = &mut self.near[y * self.cols + x];
                    if far < kept.0 {
                        *kept = (far, i as u16);
                    }
                }
            }
        }
    }

    /// Keeps every drop out of the banks and off the stones, and feels how hard it leaned.
    pub(super) fn hold(&mut self, water: &mut Water) {
        if self.pieces.is_empty() && self.boulders.is_empty() {
            return;
        }
        for d in &mut water.drops {
            if d.p[0] >= 0.0 && d.p[1] >= 0.0 && d.p[1] < HIGH {
                let (x, y) = ((d.p[0] / CELL) as usize, (d.p[1] / CELL) as usize);
                let near = (x < self.cols)
                    .then(|| self.near.get(y * self.cols + x))
                    .flatten();
                if let Some(p) = near.and_then(|n| self.pieces.get_mut(usize::from(n.1))) {
                    let whole = p.whole();
                    let (way, far) = p.off(d.p);
                    let short = THICK * whole + KEEP - far;
                    if whole > 0.25 && short > 0.0 {
                        let way = if far > 1e-3 {
                            [way[0] / far, way[1] / far]
                        } else {
                            [0.0, -1.0]
                        };
                        d.p = [d.p[0] + way[0] * short, d.p[1] + way[1] * short];
                        p.pressed = (p.pressed + short * 0.12).min(1.0);
                        if let Some(sum) = self.pushed.get_mut(usize::from(p.who)) {
                            *sum += short;
                        }
                    }
                }
            }
            for b in &self.boulders {
                let e = [d.p[0] - b.at[0], d.p[1] - b.at[1]];
                let far = e[0].hypot(e[1]);
                let short = b.wide + KEEP - far;
                if short > 0.0 && far > 1e-3 {
                    // A stone that swells pushes, it does not throw.
                    let by = short.min(3.0) / far;
                    d.p = [d.p[0] + e[0] * by, d.p[1] + e[1] * by];
                    if let Some(sum) = self.pushed.get_mut(usize::from(b.number)) {
                        *sum += short.min(3.0) * 0.5;
                    }
                }
            }
        }
    }

    /// How hard the water leaned on each lamp's banks since this was last asked, in units its
    /// drops were turned aside. Nothing for a hand that has let go: a bank it left behind does
    /// not buzz in it.
    pub(super) fn take_pushed(&mut self) -> [f32; MAX_LAMPS] {
        let mut out = std::mem::replace(&mut self.pushed, [0.0; MAX_LAMPS]);
        for (i, sum) in out.iter_mut().enumerate() {
            let stone = |b: &Boulder| usize::from(b.number) == i && b.wide > STONE + 3.0;
            if self.hands[i] == Hand::Up && !self.boulders.iter().any(stone) {
                *sum = 0.0;
            }
        }
        out
    }

    /// The capacities of every buffer: unchanged from one frame to the next.
    pub(super) fn capacities(&self) -> [usize; 3] {
        [
            self.pieces.capacity(),
            self.boulders.capacity(),
            self.near.capacity(),
        ]
    }
}
