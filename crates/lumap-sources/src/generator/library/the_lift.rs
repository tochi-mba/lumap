//! *The lift*: the door is a lift. A needle swings over a half-moon of lamps, a line of light
//! runs down the crack as the cabin comes, and the two brushed-metal halves part on somewhere
//! else every time: an underwater hall, a paper forest, a rainy alley, a space station. About
//! one stop in nine somebody in a hat is standing there already, who looks up, presses the
//! button and is shut away again. On a wide surface it is a goods lift whose one shutter rises.
//!
//! Everything is worked out from the time alone ([`moment`]), so the same time is the same
//! picture and nothing has to be remembered between frames.
//!
//! It is kept from flashing by how it is drawn. The metal's grain and sheen stay where they
//! are on the wall while a half slides, and a half only ever gets lighter away from its edge,
//! so a place gets brighter once as the light passes, once as the doors part and once as they
//! shut, then not again until the next stop, a second or more after that even at speed 10. What
//! is behind the doors runs at a twentieth of its own speed ([`SLOW`]). The music only lifts
//! the idle lamps, by the slow swell of the last bar.

use super::super::canvas::{cover, off_line, smoothstep, Canvas};
use super::super::{hash, native_size, render_sized, value_noise};
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::{PI, TAU};

/// Seconds from one stop's turn to the next, at speed 1.
const EVERY: f64 = 45.0;
/// How far into its turn a stop begins, at least, and how much later it may be: the doors part
/// 30 to 60 seconds after they last did.
const LATE: (f64, f64) = (4.0, 15.0);
/// How long the line of light takes down the crack, in seconds; the needle settles with it.
const RUN: f64 = 3.0;
/// When the doors begin to part, in seconds from the start of the stop.
const OPENS: f64 = 3.8;
/// How long they take to slide open, and to shut.
const SLIDE: f64 = 2.4;
/// How long from beginning to part to beginning to shut, on a place and on the stranger.
const STAY: (f64, f64) = (12.0, 8.0);
/// How far of its own width (or height) a half (or the shutter) slides.
const TRAVEL: f64 = 0.96;

/// How many stops make a round: every floor twice and the stranger once.
const ROUND: i64 = 9;
/// The places the doors open on, in turn, and the lamp (0 to 6) each one lights.
const FLOORS: [(GeneratorKind, u8); 4] = [
    (GeneratorKind::AbyssalHallway, 1),
    (GeneratorKind::PaperForest, 4),
    (GeneratorKind::NocturnalAlley, 2),
    (GeneratorKind::OrbitalAirlock, 5),
];
/// The lamp for the stranger's floor, which nothing else lights.
const STRANGER_LAMP: u8 = 3;
/// The last lamp of the dial; the first is 0.
const LAST_LAMP: f64 = 6.0;

/// How fast the place behind the doors runs, as a share of its own speed. The paper cranes
/// beat their wings up to twice a second and rain falls 1.3 times: at speed 10 and this rate
/// that is once a second and less.
const SLOW: f64 = 0.05;
/// How much of its light a place keeps, so that no floor (including its shared glow pass) puts
/// large bright-white regions on the doorway.
const PLACE_LIGHT: f64 = 0.78;
/// The most any part of the picture is lit, `0..=1`: nothing is ever white.
const MOST: f64 = 0.92;

/// How many times as wide as tall the picture is from where it is a goods lift.
const GOODS_FROM: f64 = 1.3;

/// Warm steel, the hall behind the stranger, the line of light and the dial's lamps.
const STEEL: [f64; 3] = [1.0, 0.93, 0.85];
const HALL: [f64; 3] = [0.95, 0.72, 0.42];
const WARM: [f64; 3] = [1.0, 0.85, 0.6];
const LAMP: [f64; 3] = [1.0, 0.72, 0.36];
const NEEDLE: [f64; 3] = [0.95, 0.88, 0.75];

/// What the doors open on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Floor {
    /// One of [`FLOORS`], by its place in the list.
    Place(usize),
    /// Somebody already standing there.
    Stranger,
}

/// One stop of the cabin.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stop {
    /// When it begins, in seconds on the look's clock.
    from: f64,
    floor: Floor,
}

impl Stop {
    /// The `n`th stop, counted from the start of the clock. The four places come in turn, so
    /// no two stops running are the same, and the stranger takes a place of their own in each
    /// round, never one of the first two.
    fn nth(n: i64) -> Self {
        let (round, turn) = (n.div_euclid(ROUND), n.rem_euclid(ROUND));
        let visit = 2 + (hash(round, 151, 1) * 7.0) as i64;
        let floor = if turn == visit {
            Floor::Stranger
        } else {
            let place = (ROUND - 1) * round + turn - i64::from(turn > visit);
            Floor::Place(place.rem_euclid(FLOORS.len() as i64) as usize)
        };
        Self {
            from: n as f64 * EVERY + LATE.0 + LATE.1 * hash(n, 157, 2),
            floor,
        }
    }

    /// How long the doors are open, from beginning to part to beginning to shut.
    fn stay(self) -> f64 {
        match self.floor {
            Floor::Place(_) => STAY.0,
            Floor::Stranger => STAY.1,
        }
    }

    /// When the doors are shut again and the cabin leaves.
    fn leaves(self) -> f64 {
        self.from + OPENS + self.stay() + SLIDE
    }

    /// Where the needle settles for it: 0 the first lamp, 1 the last.
    fn needle(self) -> f64 {
        let lamp = match self.floor {
            Floor::Place(i) => FLOORS[i].1,
            Floor::Stranger => STRANGER_LAMP,
        };
        f64::from(lamp) / LAST_LAMP
    }
}

/// Where the needle is at `t` on its way from one stop to the next: it leaves the one, swings
/// a little too far past the middle of the dial and settles on the other.
fn swing(t: f64, a: Stop, b: Stop) -> f64 {
    let (from, to) = (a.leaves(), b.from + RUN);
    let gone = ((t - from) / (to - from)).clamp(0.0, 1.0);
    let (p, q) = (a.needle(), b.needle());
    let past = if p + q < 1.0 { 0.3 } else { -0.3 };
    let aside = past * (0.5 - 0.5 * (TAU * gone).cos());
    (p + (q - p) * smoothstep(0.0, 1.0, gone) + aside).clamp(0.03, 0.97)
}

/// All there is to know about one instant.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Moment {
    /// How far open the doors are, 0 shut to 1.
    open: f64,
    /// How far down the crack the line of light is, 0 to 1, while there is one.
    run: Option<f64>,
    /// Where the needle points, 0 to 1 round the dial.
    needle: f64,
    floor: Floor,
    /// Seconds since the doors began to part (negative before).
    since: f64,
    /// Which stop it is.
    stop: i64,
}

/// What the lift is doing at `t` seconds on the look's clock.
fn moment(t: f64) -> Moment {
    let n = (t / EVERY).floor() as i64;
    let here = Stop::nth(n);
    let into = t - here.from;
    let since = into - OPENS;
    let shuts = here.stay();
    let needle = if into < RUN {
        swing(t, Stop::nth(n - 1), here)
    } else if t > here.leaves() {
        swing(t, here, Stop::nth(n + 1))
    } else {
        here.needle()
    };
    Moment {
        open: smoothstep(0.0, SLIDE, since) * (1.0 - smoothstep(shuts, shuts + SLIDE, since)),
        run: (0.0..RUN).contains(&into).then_some(into / RUN),
        needle,
        floor: here.floor,
        since,
        stop: n,
    }
}

/// The doorway in the picture, measured from its top left corner with its short side 1 long.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Doorway {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    /// Whether it is a goods lift, with one shutter that rises.
    goods: bool,
}

impl Doorway {
    /// The doorway on canvas `c`: all but the top seventh, where the dial is, and a narrow
    /// margin.
    fn on(c: &Canvas) -> Self {
        Self {
            left: 0.05,
            right: c.ax - 0.05,
            top: c.ay / 7.0,
            bottom: c.ay - 0.025,
            goods: c.ax > GOODS_FROM,
        }
    }

    fn wide(self) -> f64 {
        self.right - self.left
    }

    fn tall(self) -> f64 {
        self.bottom - self.top
    }

    /// How tall 1 is in the [`Stranger`]'s measure: the doorway's height, or less in a narrow
    /// one, so that the button is never behind the edge of a half that stays in sight.
    fn person(self) -> f64 {
        self.tall().min(2.0 * self.wide())
    }

    fn middle(self) -> f64 {
        0.5 * (self.left + self.right)
    }

    /// How far the point is inside the doorway (negative outside).
    #[inline]
    fn inside(self, x: f64, y: f64) -> f64 {
        let across = (x - self.left).min(self.right - x);
        across.min((y - self.top).min(self.bottom - y))
    }

    /// How far a half, or the shutter, reaches from where it starts to where it shuts.
    fn leaf(self) -> f64 {
        if self.goods {
            self.tall()
        } else {
            0.5 * self.wide()
        }
    }

    /// How far the point is from the edge of the half (or the shutter) that covers it when the
    /// doors are `open`: negative where they have parted. Shut, it is 0 along the crack and
    /// positive everywhere else.
    #[inline]
    fn behind_edge(self, x: f64, y: f64, open: f64) -> f64 {
        let from_crack = if self.goods {
            self.bottom - y
        } else {
            (x - self.middle()).abs()
        };
        from_crack - open * TRAVEL * self.leaf()
    }
}

/// The doors' metal: a grain worked out once a frame along the way the doors do not move, and a
/// broad matte sheen that stays where it is on the wall.
struct Metal {
    door: Doorway,
    /// How bright each row of the picture is (each column, for the shutter).
    grain: Vec<f64>,
    /// Where the sheen is and how wide, across.
    sheen: (f64, f64),
    /// How far in from its edge a half is darker, so that the crack shows.
    seam: f64,
}

impl Metal {
    fn on(c: &Canvas, door: Doorway) -> Self {
        let lines = if door.goods { c.w } else { c.h };
        let grain = (0..lines)
            .map(|i| {
                let at = (f64::from(i) + 0.5) * c.px;
                let brushed = 0.94 + 0.12 * value_noise(at * 70.0, 3.5, 0.5);
                if door.goods {
                    // The shutter's upright ribs.
                    brushed * (0.93 + 0.07 * (TAU * at / 0.11).sin())
                } else {
                    brushed
                }
            })
            .collect();
        Self {
            door,
            grain,
            sheen: (0.36 * c.ax, 0.42 * c.ax),
            seam: c.px.max(0.006),
        }
    }

    /// The metal at pixel `at`, whose middle is `(x, y)`, `edge` in from its half's edge.
    #[inline]
    fn lit(&self, at: (u32, u32), x: f64, y: f64, edge: f64) -> [f64; 3] {
        let line = if self.door.goods { at.0 } else { at.1 };
        let sheen = (-((x - self.sheen.0) / self.sheen.1).powi(2)).exp();
        let under_lamps = (-((y - self.door.top) / (0.5 * self.door.tall())).powi(2)).exp();
        // Only ever lighter away from the edge: a half that slides past a place dims it once.
        let shade = 0.35
            + 0.4 * smoothstep(0.0, self.seam, edge)
            + 0.25 * smoothstep(0.0, 0.5 * self.door.leaf(), edge);
        let v = (0.22 + 0.13 * sheen + 0.09 * under_lamps) * self.grain[line as usize] * shade;
        STEEL.map(|part| part * v)
    }
}

/// A place behind the doors: one of the tall scenes, and the part of it the doorway shows.
struct Place {
    picture: Frame,
    /// `[u0, u_span, v0, v_span]` of that part.
    shown: [f64; 4],
}

impl Place {
    /// The place `now` opens on, drawn at its own size, where its picture is kept from frame to
    /// frame, or at half that for a small canvas.
    fn at(kind: GeneratorKind, now: &Moment, c: &Canvas, door: Doorway) -> Self {
        let (w, h) = native_size(kind);
        let part = if c.w.max(c.h) < 240 { 2 } else { 1 };
        let t = 12.0 * hash(now.stop, 163, 3) + SLOW * now.since;
        let picture = render_sized(kind, t, [1.0; 4], w / part, h / part);
        // As much of the scene as fills the doorway without stretching it, less the soft dark
        // border it ends in.
        let scene = f64::from(w) / f64::from(h);
        let doorway = door.wide() / door.tall();
        let (across, down) = if doorway > scene {
            (0.92, 0.92 * scene / doorway)
        } else {
            (0.92 * doorway / scene, 0.92)
        };
        let top = (0.55 - 0.5 * down).min(0.96 - down).max(0.04);
        Self {
            picture,
            shown: [0.5 - 0.5 * across, across, top, down],
        }
    }

    /// The place at `(u, v)`, 0 to 1 across and down the doorway, smooth between its pixels.
    #[inline]
    fn lit(&self, u: f64, v: f64) -> [f64; 3] {
        let [u0, across, v0, down] = self.shown;
        let x = (u0 + across * u) * f64::from(self.picture.width) - 0.5;
        let y = (v0 + down * v) * f64::from(self.picture.height) - 0.5;
        let (xi, yi) = (x.floor(), y.floor());
        let (fx, fy) = (x - xi, y - yi);
        let (xi, yi) = (xi as i64, yi as i64);
        let near = [
            (self.picture.pixel(xi, yi), (1.0 - fx) * (1.0 - fy)),
            (self.picture.pixel(xi + 1, yi), fx * (1.0 - fy)),
            (self.picture.pixel(xi, yi + 1), (1.0 - fx) * fy),
            (self.picture.pixel(xi + 1, yi + 1), fx * fy),
        ];
        std::array::from_fn(|i| {
            let sum: f64 = near.iter().map(|(p, share)| f64::from(p[i]) * share).sum();
            PLACE_LIGHT * sum / 255.0
        })
    }
}

/// How far `(x, y)` is inside an ellipse at the origin (negative outside), near enough for an
/// edge.
#[inline]
fn in_oval(x: f64, y: f64, rx: f64, ry: f64) -> f64 {
    (1.0 - (x / rx).hypot(y / ry)) * rx.min(ry)
}

/// Somebody in a coat and a hat, dark against a dim hall. Measured from between their feet, up,
/// with the doorway 1 tall ([`Doorway::person`]).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stranger {
    /// How far aside they still look.
    aside: f64,
    /// Where their hand is.
    hand: (f64, f64),
    /// How lit the button is.
    pressed: f64,
}

impl Stranger {
    /// Where the button is.
    const BUTTON: (f64, f64) = (0.215, 0.44);

    /// What they are doing `since` seconds after the doors began to part: they look up, reach
    /// out, and hold the button until the doors have shut.
    fn at(since: f64) -> Self {
        let reach = smoothstep(4.2, 5.4, since);
        Self {
            aside: 0.014 * (1.0 - smoothstep(2.6, 3.6, since)),
            hand: (0.10 + 0.085 * reach, 0.30 + 0.13 * reach),
            pressed: smoothstep(5.5, 6.1, since),
        }
    }

    /// How far the point is inside them (negative outside).
    #[inline]
    fn inside(self, x: f64, y: f64) -> f64 {
        let coat = (0.135 - 0.09 * y - x.abs()).min(0.56 - y).min(y - 0.14);
        let shoulders = in_oval(x, y - 0.545, 0.088, 0.045);
        let legs = (0.028 - (x.abs() - 0.045).abs()).min(0.15 - y);
        let arm = 0.017 - off_line(x, y, (0.075, 0.53), self.hand);
        let hx = x - self.aside;
        let head = in_oval(hx, y - 0.645, 0.036, 0.05);
        let brim = in_oval(hx, y - 0.685, 0.078, 0.012);
        let crown = (0.042 - hx.abs()).min((y - 0.68).min(0.75 - y));
        coat.max(shoulders)
            .max(legs)
            .max(arm)
            .max(head)
            .max(brim)
            .max(crown)
    }

    /// The hall with them in it; `px` is one pixel in this measure.
    #[inline]
    fn lit(self, x: f64, y: f64, px: f64) -> [f64; 3] {
        // About as bright as the doors' own metal: they never open on a glare.
        let hall = 0.1 + 0.42 * (-(x / 0.35).powi(2) - ((y - 0.62) / 0.4).powi(2)).exp();
        let light = hall * (1.0 - 0.94 * cover(self.inside(x, y), px));
        let off = (x - Self::BUTTON.0).hypot(y - Self::BUTTON.1) / 0.014;
        let button = 0.6 * self.pressed * (-off * off).exp();
        std::array::from_fn(|i| HALL[i] * light + WARM[i] * button)
    }
}

/// What is behind the doors in one frame.
enum Behind {
    /// The doors are shut: nothing is drawn behind them.
    Shut,
    Place(Place),
    Stranger(Stranger),
}

impl Behind {
    fn at(now: &Moment, c: &Canvas, door: Doorway) -> Self {
        match now.floor {
            _ if now.open <= 0.0 => Self::Shut,
            Floor::Place(i) => Self::Place(Place::at(FLOORS[i].0, now, c, door)),
            Floor::Stranger => Self::Stranger(Stranger::at(now.since)),
        }
    }

    #[inline]
    fn lit(&self, x: f64, y: f64, door: Doorway, px: f64) -> [f64; 3] {
        match self {
            Self::Shut => [0.0; 3],
            Self::Place(place) => {
                place.lit((x - door.left) / door.wide(), (y - door.top) / door.tall())
            }
            Self::Stranger(who) => {
                let one = door.person();
                who.lit((x - door.middle()) / one, (door.bottom - y) / one, px / one)
            }
        }
    }
}

/// How bright the line of light is at the point, `run` of the way along the crack (along the
/// floor, for a goods lift): a thin line, long and soft at its ends, and a faint glow beside it.
/// It fades in at the top and out at the bottom.
#[inline]
fn crack_light(run: f64, x: f64, y: f64, door: Doorway, px: f64) -> f64 {
    let there = smoothstep(0.0, 0.15, run) * smoothstep(1.0, 0.85, run);
    let (off, along, long) = if door.goods {
        let at = door.left + run * door.wide();
        ((door.bottom - y).abs(), x - at, 0.11 * door.wide())
    } else {
        let at = door.top + run * door.tall();
        ((x - door.middle()).abs(), y - at, 0.11 * door.tall())
    };
    let line = 0.7 * cover((0.8 * px).max(0.005) - off, px);
    let glow = 0.22 * (-(off / 0.05).powi(2)).exp();
    there * (-(along / long).powi(2)).exp() * (line + glow)
}

/// The half-moon dial over the doors: seven lamps and a needle.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Dial {
    /// The needle's pivot and how far out the lamps are.
    hub: (f64, f64),
    r: f64,
    needle: f64,
    /// How lit a lamp is that the needle is nowhere near.
    idle: f64,
}

impl Dial {
    fn on(c: &Canvas, door: Doorway, needle: f64, bass: f64) -> Self {
        Self {
            hub: (door.middle(), 0.87 * door.top),
            r: (0.66 * door.top).min(0.36 * c.ax),
            needle,
            idle: 0.16 + 0.12 * bass,
        }
    }

    /// Where something `round` the dial (0 left to 1 right) and `out` from the pivot is, from
    /// the pivot, up.
    #[inline]
    fn place(round: f64, out: f64) -> (f64, f64) {
        let (s, co) = (PI * (1.0 - round)).sin_cos();
        (out * co, out * s)
    }

    /// The dial's light at the point.
    #[inline]
    fn lit(self, x: f64, y: f64, px: f64) -> [f64; 3] {
        let (dx, dy) = (x - self.hub.0, self.hub.1 - y);
        let from_hub = dx.hypot(dy);
        if from_hub > 1.6 * self.r {
            return [0.0; 3];
        }
        let plate = 0.06 * cover(1.2 * self.r - from_hub, px) * cover(dy + 0.12 * self.r, px);
        // The nearest lamp is the only one near enough to matter.
        let round = 1.0 - dy.max(0.0).atan2(dx) / PI;
        let nearest = (round * LAST_LAMP).round();
        let (lx, ly) = Self::place(nearest / LAST_LAMP, self.r);
        let from_lamp = (dx - lx).hypot(dy - ly);
        let size = 0.085 * self.r;
        let near = (self.needle * LAST_LAMP - nearest) / 0.55;
        let level = self.idle + (0.85 - self.idle) * (-near * near).exp();
        let halo = 0.3 * (-(from_lamp / (2.0 * size)).powi(2)).exp();
        let lamp = plate + level * (cover(size - from_lamp, px) + halo);
        let tip = Self::place(self.needle, 0.78 * self.r);
        let half = (0.022 * self.r).max(0.6 * px);
        let needle = 0.62 * cover(half - off_line(dx, dy, (0.0, 0.0), tip), px);
        std::array::from_fn(|i| (LAMP[i] * lamp).max(NEEDLE[i] * needle))
    }
}

/// Draws the lift at `t` seconds on the look's own clock.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let now = moment(t);
    let door = Doorway::on(&c);
    let metal = Metal::on(&c, door);
    let behind = Behind::at(&now, &c, door);
    let dial = Dial::on(&c, door, now.needle, f64::from(pulse.clamped().bass));
    c.paint(color, move |px, py| {
        let (u, v) = c.uv(px, py);
        let (x, y) = (u * c.ax, v * c.ay);
        let inside = door.inside(x, y);
        let doorway = cover(inside, c.px);
        let mut rgb = [0.0_f64; 3];
        if doorway < 1.0 {
            // A thin steel frame round the doorway, the dial over it, and true black.
            let frame = 0.16 * cover(0.008 - (inside + 0.014).abs(), c.px);
            let lamps = dial.lit(x, y, c.px);
            rgb = std::array::from_fn(|i| (STEEL[i] * frame + lamps[i]) * (1.0 - doorway));
        }
        if doorway > 0.0 {
            let edge = door.behind_edge(x, y, now.open);
            // Shut, the halves meet: metal right up to the crack, and nothing behind it.
            let covered = if now.open > 0.0 {
                cover(edge, c.px)
            } else {
                1.0
            };
            let seen = if covered < 1.0 {
                behind.lit(x, y, door, c.px)
            } else {
                [0.0; 3]
            };
            let steel = if covered > 0.0 {
                metal.lit((px, py), x, y, edge)
            } else {
                [0.0; 3]
            };
            let line = now
                .run
                .map_or(0.0, |run| crack_light(run, x, y, door, c.px));
            for (i, part) in rgb.iter_mut().enumerate() {
                let lit = seen[i] * (1.0 - covered) + steel[i] * covered + WARM[i] * line;
                *part += lit * doorway;
            }
        }
        rgb.map(|part| part.min(MOST))
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "the_lift_tests.rs"]
mod tests;
