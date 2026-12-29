//! How a pet's parts take the light: one lamp high to the left, a soft fill, and a bright rim
//! so that the outline carries on a wall. Nothing on it is ever black but its pupils, because
//! black is no light and would look like a hole.

use super::shapes::{add, dot, mix, mix3, scale, step, Hit, Place, V3};
use lumap_core::pet::{PetBuild, PetEyes, PetKind, PetMade, PetPattern};

/// What covers a part.
#[derive(Debug, Clone, Copy)]
pub enum Paint {
    /// Its coat: the main colour, a paler belly from `belly` down (in the part's own up), and
    /// its marks.
    Coat { belly: f32, marks: bool },
    /// The coat of its face: a paler muzzle at `muzzle` (how low, how high), rosy cheeks and a
    /// mouth.
    Face {
        muzzle: [f32; 2],
        cheeks: [f32; 2],
        /// How low its mouth is and how wide (0 none).
        mouth: [f32; 2],
    },
    /// One colour.
    Plain(V3),
    /// Two colours in bands along its up.
    Bands(V3, V3, f32),
    /// A lamp.
    Lamp(V3),
    /// An eye.
    Eye(Eye),
}

/// One eye.
#[derive(Debug, Clone, Copy)]
pub struct Eye {
    /// Half its width and height.
    pub r: [f32; 2],
    pub gaze: [f32; 2],
    pub open: f32,
    pub glad: f32,
    pub style: PetEyes,
}

/// One part of a pet: shapes melted together, with one covering.
#[derive(Debug, Clone)]
pub struct Part {
    pub solids: Vec<super::shapes::Solid>,
    pub melt: f32,
    pub paint: Paint,
    /// Where the marks and the belly are measured from.
    pub place: Place,
    /// How much of the wall behind it hides: `1.0` all.
    pub thick: f32,
    /// How little of it is left at the ground: `1.0` all of it, `0.0` it fades away.
    pub hem: f32,
}

const LAMP: V3 = [-0.42, 0.72, 0.55];
const WHITE: V3 = [1.0, 0.97, 0.9];

fn noise(x: f32, y: f32) -> f32 {
    let h = |i: f32, j: f32| {
        let n = (i as i32)
            .wrapping_mul(374_761_393)
            .wrapping_add((j as i32).wrapping_mul(668_265_263));
        let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
    };
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (step(0.0, 1.0, x - i), step(0.0, 1.0, y - j));
    mix(
        mix(h(i, j), h(i + 1.0, j), u),
        mix(h(i, j + 1.0), h(i + 1.0, j + 1.0), u),
        v,
    )
}

/// Whether a kind stands up and faces the room, rather than showing its side.
fn stands_up(kind: PetKind) -> bool {
    matches!(
        kind,
        PetKind::Owl | PetKind::Slime | PetKind::Ghost | PetKind::Octopus | PetKind::Robot
    )
}

/// How much of a mark is at `p` on the coat (part's own terms).
fn mark(pattern: PetPattern, upright: bool, p: V3) -> f32 {
    match pattern {
        PetPattern::Plain => 0.0,
        PetPattern::Spots => {
            let (u, v) = (p[2] * 2.7 + p[0] * 1.6, p[1] * 2.7 + 0.35);
            let row = v.floor();
            let u = u + 0.5 * (row.rem_euclid(2.0));
            let cell = u.floor();
            let size = 0.25 + 0.1 * noise(cell * 3.1 + 0.5, row * 5.3 + 0.5);
            let off = (u - cell - 0.5).hypot(v - row - 0.5);
            step(size + 0.05, size - 0.05, off)
        }
        PetPattern::Stripes if upright => {
            // Round it, like a bee's: across its back would be a stain on its brow.
            let wave = ((p[1] + 0.06 * (p[0] * 3.0).cos()) * 9.0).sin();
            step(0.25, 0.5, wave)
        }
        PetPattern::Stripes => {
            let bend = 0.25 * (p[1] * 3.0).sin();
            let wave = ((p[2] + bend + p[0] * 0.2) * 8.5).sin();
            let high = step(-0.12, 0.25, p[1]);
            step(0.35, 0.6, wave) * high
        }
        PetPattern::Patches => {
            let n = noise(p[2] * 1.7 + 3.3 + p[0], p[1] * 1.7 + 7.9 + p[0] * 0.6);
            step(0.53, 0.6, n)
        }
        PetPattern::Stars => {
            let (u, v) = (p[2] * 2.2 + p[0] * 1.3, p[1] * 2.2 + 0.2);
            let row = v.floor();
            let u = u + 0.5 * row.rem_euclid(2.0);
            star(u - u.floor() - 0.5, v - row - 0.5, 0.36)
        }
    }
}

/// A five-pointed star `r` wide.
fn star(x: f32, y: f32, r: f32) -> f32 {
    let turn = std::f32::consts::TAU / 5.0;
    let a = (x.atan2(y) + 0.5 * turn).rem_euclid(turn) - 0.5 * turn;
    let edge = r * mix(1.0, 0.45, (a.abs() / (0.5 * turn)).min(1.0));
    let l = x.hypot(y);
    step(edge + 0.04, edge - 0.04, l)
}

/// A soft round spot `r` wide about `c`.
fn spot(p: V3, c: [f32; 2], r: f32) -> f32 {
    step(r, r * 0.35, (p[0].abs() - c[0]).hypot(p[1] - c[1]))
}

/// How much of a mouth is at `p`: two small bows that meet under the nose.
fn smile(p: V3, [low, wide]: [f32; 2]) -> f32 {
    if wide <= 0.0 || p[2] < 0.0 {
        return 0.0;
    }
    let half = wide * 0.5;
    let (x, y) = (p[0].abs() - half, p[1] - low);
    let bow = if y < 0.0 {
        ((x / half).hypot(y / (half * 0.8)) - 1.0).abs() * half * 0.9
    } else {
        // The ends turn up and stop.
        (x.abs() - half).hypot(y)
    };
    step(0.032, 0.014, bow)
}

/// The dyes and stuff of one pet.
pub struct Dye<'a> {
    pub build: &'a PetBuild,
    /// Its fur, feathers and so on leave a grain; jelly and metal shine.
    pub grain: f32,
    pub shine: f32,
    /// Light passes through it.
    pub clear: f32,
}

impl Dye<'_> {
    /// The colour of `part` at `(x, y)`, where it is `h`.
    pub fn colour(&self, part: &Part, h: &Hit, x: f32, y: f32) -> V3 {
        let world = [x, y, h.z];
        let p = part.place.local(super::shapes::sub(world, part.place.at));
        let b = self.build;
        let (base, own) = match part.paint {
            Paint::Lamp(c) => {
                let hot = step(0.2, 1.0, h.n[2]);
                return mix3(c, [1.0, 1.0, 0.96], 0.25 + 0.65 * hot);
            }
            Paint::Eye(eye) => return self.eye(&eye, p, h),
            Paint::Plain(c) => (c, false),
            Paint::Bands(a, c, wide) => {
                let wave = (p[1] / wide * std::f32::consts::PI).sin();
                (mix3(a, c, step(-0.15, 0.15, wave)), false)
            }
            Paint::Coat { belly, marks } => {
                let under = part.place.local(h.n)[1];
                let pale = step(belly + 0.2, belly - 0.2, p[1] + under * 0.12);
                let mut c = b.main;
                if marks {
                    c = mix3(c, self.marks(), mark(b.pattern, stands_up(b.kind), p));
                }
                (mix3(c, b.second, pale * 0.9), true)
            }
            Paint::Face {
                muzzle,
                cheeks,
                mouth,
            } => {
                let pale = step(
                    1.0,
                    0.72,
                    (p[0] / 0.36).hypot((p[1] - muzzle[0]) / muzzle[1].max(0.05)),
                );
                let mut c = b.main;
                if matches!(
                    b.pattern,
                    PetPattern::Stripes | PetPattern::Patches | PetPattern::Stars
                ) {
                    // Three bars on the brow, one patch over an eye, or a bright forehead star.
                    let brow = match b.pattern {
                        PetPattern::Stripes => {
                            step(0.2, 0.32, p[1])
                                * step(0.3, 0.7, (p[0] * 17.0).cos())
                                * step(0.3, 0.24, p[0].abs())
                        }
                        PetPattern::Stars => star(p[0] - 0.14, p[1] - 0.28, 0.19),
                        _ => step(0.36, 0.3, (p[0] - 0.32).hypot(p[1] - 0.06)),
                    };
                    c = mix3(c, self.marks(), brow);
                }
                let c = mix3(c, b.second, if muzzle[1] > 0.0 { pale } else { 0.0 });
                let rosy = [1.0, mix(0.42, b.glow[1], 0.2), mix(0.45, b.glow[2], 0.2)];
                let c = mix3(c, rosy, 0.5 * spot(p, cheeks, 0.17));
                (mix3(c, deep(b.main, 0.22), smile(p, mouth)), true)
            }
        };
        match b.made_of {
            PetMade::Fur => self.lit(base, own, h, p),
            PetMade::Light => glass(base, h),
            PetMade::Neon => tube(base, h),
        }
    }

    /// The colour of its marks: its second colour, or a bright star hue that stays legible
    /// even when the kind's own glow matches its coat (as on dog, bunny, and axolotl).
    fn marks(&self) -> V3 {
        if self.build.pattern == PetPattern::Stars {
            let glow_star = mix3(self.build.glow, WHITE, 0.25);
            let dist = |c: V3| {
                (c[0] - self.build.main[0]).abs()
                    + (c[1] - self.build.main[1]).abs()
                    + (c[2] - self.build.main[2]).abs()
            };
            if dist(glow_star) >= 0.55 {
                glow_star
            } else {
                [
                    [1.0, 0.94, 0.35],
                    [0.45, 0.95, 1.0],
                    WHITE,
                ]
                .into_iter()
                .max_by(|a, b| dist(*a).total_cmp(&dist(*b)))
                .unwrap_or(WHITE)
            }
        } else if self.build.pattern == PetPattern::Stripes {
            // Stripes go deeper, not paler, so that they part from the belly.
            deep(self.build.main, 0.62)
        } else {
            self.build.second
        }
    }

    fn lit(&self, base: V3, own: bool, h: &Hit, p: V3) -> V3 {
        let lamp = dot(h.n, LAMP);
        let soft = ((lamp + 0.45) / 1.45).clamp(0.0, 1.0);
        let sky = 0.5 + 0.5 * h.n[1];
        let grain = if own && self.grain > 0.0 {
            let long = noise(p[2] * 34.0 + p[0] * 38.0, p[1] * 13.0 + p[2] * 5.0);
            1.0 + self.grain * (long - 0.5)
        } else {
            1.0
        };
        let light = (0.16 + 0.8 * soft * soft + 0.16 * sky) * grain;
        // The shade keeps its colour: it goes deeper, not greyer.
        let dark = deep(base, 0.5);
        let mut c = mix3(dark, base, light.clamp(0.0, 1.0));
        if own && self.clear > 0.0 {
            // Light goes in at the top and comes out low on the far side.
            let through = step(0.4, -0.8, lamp) * self.clear;
            c = mix3(c, mix3(base, WHITE, 0.3), through * 0.75);
        }
        let edge = (1.0 - h.n[2]).clamp(0.0, 1.0);
        let rim = edge * edge * edge * (0.35 + 0.65 * sky);
        c = add(c, scale(mix3(base, self.build.glow, 0.15), rim * 0.6));
        let glint = dot(h.n, [-0.27, 0.46, 0.846]).max(0.0);
        let sheen = glint.powi(14) * 0.14 + self.shine * glint.powi(60);
        add(c, scale(WHITE, sheen))
    }

    fn eye(&self, eye: &Eye, p: V3, h: &Hit) -> V3 {
        let (u, v) = (p[0] / eye.r[0], p[1] / eye.r[1]);
        let glow = self.build.glow;
        let neon = self.build.made_of == PetMade::Neon;
        let coat = if neon {
            scale(self.build.main, 0.12)
        } else {
            let light = 0.72 + 0.25 * h.n[1].max(0.0);
            scale(self.build.main, light)
        };
        let ink = mix3([0.05, 0.03, 0.08], self.build.main, 0.08);
        if eye.glad > 0.5 || eye.open < 0.12 {
            // Shut: one curved line, up when it is glad and down when it sleeps.
            let bow = if eye.glad > 0.5 { -0.75 } else { 0.55 };
            let line = (v - bow * u * u + bow * 0.4).abs();
            let on = step(0.3, 0.16, line) * step(0.95, 0.8, u.abs());
            let ink = if neon {
                mix3(self.build.main, WHITE, 0.4)
            } else {
                deep(self.build.main, 0.2)
            };
            return mix3(coat, ink, on);
        }
        let mut c = match eye.style {
            PetEyes::Glow => {
                let k = u.hypot(v);
                mix3([1.0; 3], glow, step(0.25, 0.85, k))
            }
            style => {
                let (gu, gv) = (u - eye.gaze[0] * 0.24, v - eye.gaze[1] * 0.2);
                let k = gu.hypot(gv);
                let white = scale([1.0, 0.98, 0.93], 0.86 + 0.14 * h.n[1].max(0.0));
                let ring = mix3(glow, WHITE, 0.15);
                let (iris, wide, tall) = match style {
                    PetEyes::Slit => (0.93, 0.34, 0.8),
                    PetEyes::Sparkle => (0.9, 0.8, 0.8),
                    _ => (0.88, 0.76, 0.76),
                };
                let c = mix3(white, ring, step(iris + 0.05, iris - 0.05, k));
                let pupil = step(1.08, 0.94, (gu / wide).hypot(gv / tall));
                let c = mix3(c, ink, pupil);
                // A little light gathers low in the dark, opposite the glint.
                let pooled = step(0.6, 0.1, (gu - 0.12).hypot(gv + 0.45)) * pupil;
                let c = mix3(c, scale(ring, 0.6), pooled * 0.4);
                if style == PetEyes::Sparkle {
                    let s = star(gu + 0.08, gv - 0.12, 0.5);
                    mix3(c, [1.0; 3], s)
                } else {
                    let big = step(0.28, 0.2, (gu + 0.26).hypot(gv - 0.34));
                    let small = step(0.14, 0.09, (gu - 0.28).hypot(gv + 0.24));
                    mix3(c, [1.0; 3], big.max(small * 0.8))
                }
            }
        };
        let widest = if eye.style == PetEyes::Dreamy {
            0.6
        } else {
            1.0
        };
        let lid = mix(-1.1, 1.15, eye.open.min(widest)) + 0.34 * (0.7 - u * u);
        let shut = step(lid - 0.05, lid + 0.05, v);
        c = mix3(c, coat, shut);
        // The lid throws a thin dark line on the eye.
        let line = step(0.14, 0.03, (v - lid).abs());
        if eye.open.min(widest) < 0.97 {
            c = mix3(c, ink, line * 0.8);
        }
        c
    }
}

/// `c` in the shade: darker and stronger in colour, `k` of its light left.
pub fn deep(c: V3, k: f32) -> V3 {
    let top = c[0].max(c[1]).max(c[2]).max(1e-3);
    c.map(|v| v * k * (0.55 + 0.45 * v / top))
}

/// Made of light: hardly there in the middle, bright at every edge.
fn glass(base: V3, h: &Hit) -> V3 {
    let edge = (1.0 - h.n[2]).clamp(0.0, 1.0);
    let c = scale(base, 0.3 + 0.75 * edge);
    add(c, scale(WHITE, 0.55 * edge.powi(4)))
}

/// A neon tube along the outline, and nearly nothing inside it.
fn tube(base: V3, h: &Hit) -> V3 {
    const WIDE: f32 = 0.05;
    let on = step(1.0, 0.35, ((h.d + WIDE) / WIDE).abs());
    let core = step(0.5, 0.0, ((h.d + WIDE) / WIDE).abs());
    let line = mix3(base, WHITE, 0.55 * core);
    add(scale(base, 0.07), scale(line, on))
}
