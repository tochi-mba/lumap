//! The solid shapes a pet is put together from, seen from straight in front.
//!
//! The world is x to the right, y up and z towards whoever looks, one unit being about half a
//! body. A shape answers one question for a point of the picture: how far that point is from
//! its outline, how near its front is there and which way that front faces. Shapes of one part
//! melt into each other; parts lie in front of or behind each other.

/// A point or a direction.
pub type V3 = [f32; 3];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, k: f32) -> V3 {
    a.map(|v| v * k)
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 1e-6 {
        scale(a, 1.0 / l)
    } else {
        [0.0, 0.0, 1.0]
    }
}
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn mix3(a: V3, b: V3, t: f32) -> V3 {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}
/// `0.0` at or before `a`, `1.0` at or after `b`, gently between.
pub fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A place with its own directions: across, up and forward.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    pub at: V3,
    pub across: V3,
    pub up: V3,
    pub ahead: V3,
}

impl Place {
    /// At `at`, turned `yaw` (0 looks out of the wall, positive to the right), nose up by
    /// `pitch` and tilted by `roll`.
    pub fn new(at: V3, yaw: f32, pitch: f32, roll: f32) -> Self {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sr, cr) = roll.sin_cos();
        let level = [sy, 0.0, cy];
        let across = [cy, 0.0, -sy];
        let up = [0.0, 1.0, 0.0];
        let ahead = add(scale(level, cp), scale(up, sp));
        let up = add(scale(up, cp), scale(level, -sp));
        Self {
            at,
            across: add(scale(across, cr), scale(up, sr)),
            up: add(scale(up, cr), scale(across, -sr)),
            ahead,
        }
    }

    /// The world point `across`, `up` and `ahead` of here.
    pub fn point(&self, p: V3) -> V3 {
        add(self.at, self.turn(p))
    }

    /// A direction of this place in the world.
    pub fn turn(&self, p: V3) -> V3 {
        add(
            add(scale(self.across, p[0]), scale(self.up, p[1])),
            scale(self.ahead, p[2]),
        )
    }

    /// A world direction in this place's own terms.
    pub fn local(&self, v: V3) -> V3 {
        [dot(v, self.across), dot(v, self.up), dot(v, self.ahead)]
    }

    /// The same directions somewhere else.
    pub fn moved(&self, p: V3) -> Self {
        Self {
            at: self.point(p),
            ..*self
        }
    }

    /// Turned further about its own axes: `yaw` to its across side, `pitch` up, then `roll`.
    pub fn turned(&self, yaw: f32, pitch: f32, roll: f32) -> Self {
        let r = Self::new([0.0; 3], yaw, pitch, roll);
        Self {
            at: self.at,
            across: self.turn(r.across),
            up: self.turn(r.up),
            ahead: self.turn(r.ahead),
        }
    }
}

/// What a shape is at one point of the picture.
#[derive(Debug, Clone, Copy)]
pub struct Hit {
    /// Distance to the outline, negative inside.
    pub d: f32,
    /// How near its front is (outside: how near its edge is, falling off quickly).
    pub z: f32,
    /// Which way the front faces.
    pub n: V3,
}

/// How fast a shape's nearness falls off outside its outline, so that it gives way to the
/// shape that is really there.
const FALL: f32 = 3.0;

/// One solid shape.
#[derive(Debug, Clone)]
pub enum Solid {
    /// An egg: the centre, the six numbers of its quadratic form, and half its width and height
    /// as it is seen.
    Egg { at: V3, q: [f32; 6], half: [f32; 2] },
    /// A rod from `a` to `b`, thick `ra` at one end and `rb` at the other.
    Rod { a: V3, b: V3, ra: f32, rb: f32 },
    /// A rod that bends: points along it, and how thick it is at each.
    Chain(Vec<(V3, f32)>),
    /// A box with rounded edges, or a drum of the same size when `drum`.
    Block {
        place: Place,
        half: V3,
        round: f32,
        drum: bool,
    },
    /// A thin sheet: its corners, and the plane they lie in.
    Sheet {
        at: V3,
        n: V3,
        corners: Vec<[f32; 2]>,
        round: f32,
    },
    /// A thin hoop.
    Hoop {
        place: Place,
        r: [f32; 2],
        wire: f32,
    },
}

/// An egg with radii `r` (across, up, ahead) at `place`.
pub fn egg(place: &Place, r: V3) -> Solid {
    let k = r.map(|v| 1.0 / (v * v).max(1e-6));
    let axes = [place.across, place.up, place.ahead];
    let mut q = [0.0; 6];
    for (a, k) in axes.iter().zip(k) {
        q[0] += k * a[0] * a[0];
        q[1] += k * a[1] * a[1];
        q[2] += k * a[2] * a[2];
        q[3] += k * a[0] * a[1];
        q[4] += k * a[0] * a[2];
        q[5] += k * a[1] * a[2];
    }
    Solid::Egg {
        at: place.at,
        q,
        half: [0, 1].map(|i| {
            let s = axes
                .iter()
                .zip(r)
                .fold(0.0, |s, (a, r)| s + (a[i] * r).powi(2));
            s.sqrt()
        }),
    }
}

/// A ball.
pub fn ball(at: V3, r: f32) -> Solid {
    Solid::Rod {
        a: at,
        b: at,
        ra: r,
        rb: r,
    }
}

/// A rod.
pub fn rod(a: V3, b: V3, ra: f32, rb: f32) -> Solid {
    Solid::Rod { a, b, ra, rb }
}

/// A sheet with its corners given at `place` (across and up); its flat side faces ahead.
pub fn sheet(place: &Place, corners: &[[f32; 2]], round: f32) -> Solid {
    let n = if place.ahead[2] < 0.0 {
        scale(place.ahead, -1.0)
    } else {
        place.ahead
    };
    Solid::Sheet {
        at: place.at,
        n,
        corners: corners
            .iter()
            .map(|c| {
                let p = place.point([c[0], c[1], 0.0]);
                [p[0], p[1]]
            })
            .collect(),
        round,
    }
}

impl Solid {
    /// Left, bottom, right and top of it.
    pub fn bounds(&self) -> [f32; 4] {
        let around = |p: V3, r: f32| [p[0] - r, p[1] - r, p[0] + r, p[1] + r];
        match self {
            Self::Egg { at, half, .. } => [
                at[0] - half[0],
                at[1] - half[1],
                at[0] + half[0],
                at[1] + half[1],
            ],
            Self::Rod { a, b, ra, rb } => join(around(*a, *ra), around(*b, *rb)),
            Self::Chain(p) => p
                .iter()
                .fold(NOWHERE, |b, (at, r)| join(b, around(*at, *r))),
            Self::Block { place, half, .. } => around(place.at, dot(*half, *half).sqrt()),
            Self::Sheet { corners, round, .. } => corners
                .iter()
                .fold(NOWHERE, |b, c| join(b, around([c[0], c[1], 0.0], *round))),
            Self::Hoop { place, r, wire } => around(place.at, r[0].max(r[1]) + wire),
        }
    }

    pub fn at(&self, x: f32, y: f32) -> Hit {
        match self {
            Self::Egg { at, q, .. } => egg_at(*at, q, x, y),
            Self::Rod { a, b, ra, rb } => rod_at(*a, *b, *ra, *rb, x, y),
            Self::Chain(p) => chain_at(p, x, y),
            Self::Block {
                place,
                half,
                round,
                drum,
            } => block_at(place, *half, *round, *drum, x, y),
            Self::Sheet {
                at,
                n,
                corners,
                round,
            } => {
                let d = corners_at(corners, x, y) - round;
                let nz = n[2].max(0.2);
                let z = at[2] - (n[0] * (x - at[0]) + n[1] * (y - at[1])) / nz;
                Hit {
                    d,
                    z: z - d.max(0.0) * FALL,
                    n: *n,
                }
            }
            Self::Hoop { place, r, wire } => hoop_at(place, *r, *wire, x, y),
        }
    }
}

/// A shape that is nowhere near.
const AWAY: Hit = Hit {
    d: 9.0,
    z: -99.0,
    n: [0.0, 0.0, 1.0],
};

/// Bounds that hold nothing.
pub const NOWHERE: [f32; 4] = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];

/// Bounds round both.
pub fn join(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn egg_at(at: V3, q: &[f32; 6], x: f32, y: f32) -> Hit {
    let (x, y) = (x - at[0], y - at[1]);
    let [xx, yy, zz, xy, xz, yz] = *q;
    // The outline is the ellipse left when the direction of view is taken out.
    let (ox, oy, oxy) = (xx - xz * xz / zz, yy - yz * yz / zz, xy - xz * yz / zz);
    let (gx, gy) = (ox * x + oxy * y, oxy * x + oy * y);
    let k2 = (x * gx + y * gy).max(1e-9);
    let k = k2.sqrt();
    let d = (k - 1.0) * k / gx.hypot(gy).max(1e-6);
    let slant = -(xz * x + yz * y) / zz;
    let (px, py, z) = if k < 1.0 {
        (x, y, slant + ((1.0 - k2) / zz).sqrt())
    } else {
        (x / k, y / k, slant / k)
    };
    let n = unit([
        xx * px + xy * py + xz * z,
        xy * px + yy * py + yz * z,
        xz * px + yz * py + zz * z,
    ]);
    Hit {
        d,
        z: at[2] + z - d.max(0.0) * FALL,
        n,
    }
}

fn rod_at(a: V3, b: V3, ra: f32, rb: f32, x: f32, y: f32) -> Hit {
    let (px, py) = (x - a[0], y - a[1]);
    let (bx, by) = (b[0] - a[0], b[1] - a[1]);
    let long = bx * bx + by * by;
    let h = if long > 1e-9 {
        ((px * bx + py * by) / long).clamp(0.0, 1.0)
    } else if rb > ra || (b[2] > a[2] && rb >= ra) {
        1.0
    } else {
        0.0
    };
    let (dx, dy) = (px - bx * h, py - by * h);
    let r = mix(ra, rb, h);
    let off = dx.hypot(dy);
    let d = off - r;
    let rise = (r * r - off * off).max(0.0).sqrt();
    let edge = off.max(r).max(1e-6);
    Hit {
        d,
        z: mix(a[2], b[2], h) + rise - d.max(0.0) * FALL,
        n: [dx / edge, dy / edge, rise / r.max(1e-6)],
    }
}

/// How near in depth two pieces of a bent rod are for their surfaces to run into one another.
const JOINT: f32 = 0.14;

/// A bent rod: its pieces share their roundness where they meet, so no joint shows.
fn chain_at(points: &[(V3, f32)], x: f32, y: f32) -> Hit {
    let pieces = || {
        points
            .windows(2)
            .map(|w| rod_at(w[0].0, w[1].0, w[0].1, w[1].1, x, y))
    };
    let mut all = AWAY;
    for h in pieces() {
        all.d = all.d.min(h.d);
        all.z = all.z.max(h.z);
    }
    if all.d > 0.1 {
        // Too far away to be seen: only the distance matters.
        return all;
    }
    let mut n = [0.0; 3];
    for h in pieces() {
        let near = ((h.z - all.z) / JOINT + 1.0).max(0.0);
        n = add(n, scale(h.n, near * near));
    }
    all.n = unit(n);
    all
}

fn block_at(place: &Place, half: V3, round: f32, drum: bool, x: f32, y: f32) -> Hit {
    let inner = half.map(|h| (h - round).max(0.0));
    // The signed distance in the block's own terms.
    let sd = |p: V3| {
        let q = if drum {
            [p[0].hypot(p[2]) - inner[0], p[1].abs() - inner[1], -1.0]
        } else {
            [
                p[0].abs() - inner[0],
                p[1].abs() - inner[1],
                p[2].abs() - inner[2],
            ]
        };
        let out = q.map(|v| v.max(0.0));
        dot(out, out).sqrt() + q[0].max(q[1]).max(q[2]).min(0.0) - round
    };
    let reach = dot(half, half).sqrt();
    let from = place.local([x - place.at[0], y - place.at[1], reach]);
    let look = place.local([0.0, 0.0, -1.0]);
    let along = |s: f32| add(from, scale(look, s));
    let (mut s, mut near, mut at) = (0.0, f32::MAX, 0.0);
    let mut hit = false;
    for _ in 0..24 {
        let d = sd(along(s));
        if d < near {
            (near, at) = (d, s);
        }
        if d < 2e-3 {
            hit = true;
            break;
        }
        s += d;
        if s > 2.0 * reach {
            break;
        }
    }
    let p = along(at);
    let e = 5e-3;
    let g = [0, 1, 2].map(|i| {
        let (mut a, mut b) = (p, p);
        a[i] += e;
        b[i] -= e;
        sd(a) - sd(b)
    });
    let n = unit(place.turn(g));
    // Inside, how far to the edge: the deepest the ray goes, tried at a few places.
    let d = if hit {
        (1..8).fold(near.min(0.0), |m, i| {
            let far = mix(at, 2.0 * reach - at, i as f32 / 8.0);
            m.min(sd(along(far)))
        })
    } else {
        near
    };
    Hit {
        d,
        z: place.at[2] + reach - at - d.max(0.0) * FALL,
        n: [n[0], n[1], n[2].max(0.0)],
    }
}

fn hoop_at(place: &Place, r: [f32; 2], wire: f32, x: f32, y: f32) -> Hit {
    let n = place.ahead;
    if n[2] < 0.15 {
        return AWAY;
    }
    let (dx, dy) = (x - place.at[0], y - place.at[1]);
    let dz = -(n[0] * dx + n[1] * dy) / n[2];
    let p = place.local([dx, dy, dz]);
    let k = (p[0] / r[0]).hypot(p[1] / r[1]).max(1e-4);
    let off = (k - 1.0) * r[0].min(r[1]);
    let d = off.abs() - wire;
    let side = (off / wire).clamp(-1.0, 1.0);
    let out = [p[0] / k * side, p[1] / k * side, 0.0];
    let rise = (1.0 - side * side).sqrt();
    Hit {
        d,
        z: place.at[2] + dz + wire * rise - d.max(0.0) * FALL,
        n: unit(add(scale(place.turn(out), 1.0 / r[0]), [0.0, 0.0, rise])),
    }
}

fn corners_at(c: &[[f32; 2]], x: f32, y: f32) -> f32 {
    let mut near = f32::MAX;
    let mut inside = false;
    let mut j = c.len() - 1;
    for i in 0..c.len() {
        let (ex, ey) = (c[j][0] - c[i][0], c[j][1] - c[i][1]);
        let (wx, wy) = (x - c[i][0], y - c[i][1]);
        let h = ((wx * ex + wy * ey) / (ex * ex + ey * ey).max(1e-9)).clamp(0.0, 1.0);
        let (bx, by) = (wx - ex * h, wy - ey * h);
        near = near.min(bx * bx + by * by);
        if (c[i][1] > y) != (c[j][1] > y) && x < ex * (y - c[i][1]) / ey + c[i][0] {
            inside = !inside;
        }
        j = i;
    }
    let d = near.sqrt();
    if inside {
        -d
    } else {
        d
    }
}

/// `solids` melted together over `melt` at one point.
pub fn melted(solids: &[&Solid], melt: f32, x: f32, y: f32) -> Hit {
    let mut all: Option<Hit> = None;
    for s in solids {
        let h = s.at(x, y);
        all = Some(match all {
            None => h,
            Some(_) if melt <= 0.0 => {
                let a = all.unwrap_or(h);
                if h.z > a.z {
                    Hit {
                        d: h.d.min(a.d),
                        ..h
                    }
                } else {
                    Hit {
                        d: h.d.min(a.d),
                        ..a
                    }
                }
            }
            Some(a) => {
                let k = (melt - (a.d - h.d).abs()).max(0.0) / melt;
                let w = step(-1.0, 1.0, (h.z - a.z) / melt);
                Hit {
                    d: a.d.min(h.d) - k * k * melt * 0.25,
                    z: a.z.max(h.z),
                    n: mix3(a.n, h.n, w),
                }
            }
        });
    }
    let h = all.unwrap_or(AWAY);
    Hit { n: unit(h.n), ..h }
}
