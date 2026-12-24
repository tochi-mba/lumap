//! Dancers of light: a body of eleven round bones that steps, sways and throws its arms about,
//! never the same way twice, for a room with nobody in it and for each lamp.

/// A bone: from, to, and how thick at each end, in pixels.
type Bone = ([f32; 2], [f32; 2], f32, f32);

/// One dancer in one moment.
#[derive(Debug, Clone, Copy)]
pub(super) struct Dancer {
    /// Between its feet, in pixels, and how tall it is.
    pub(super) feet: [f32; 2],
    pub(super) tall: f32,
    /// The dance's clock, and a number that makes this one dance its own way.
    pub(super) t: f32,
    pub(super) own: f32,
    /// How high it is off the ground, as a share of its height, and how hard it dances, 0 to 1.
    pub(super) leap: f32,
    pub(super) wild: f32,
}

fn add(a: [f32; 2], angle: f32, len: f32) -> [f32; 2] {
    // From hanging straight down, turning toward the right.
    [a[0] + angle.sin() * len, a[1] + angle.cos() * len]
}

/// The joint between `a` and `b` of two bones `len` long, bent toward `side`.
fn knee(a: [f32; 2], b: [f32; 2], len: f32, side: f32) -> [f32; 2] {
    let d = [b[0] - a[0], b[1] - a[1]];
    let far = d[0].hypot(d[1]).max(1e-3);
    let out = (len * len - far * far * 0.25).max(0.0).sqrt() * side;
    [
        (a[0] + b[0]) * 0.5 - d[1] / far * out,
        (a[1] + b[1]) * 0.5 + d[0] / far * out,
    ]
}

impl Dancer {
    /// Its bones as it stands now.
    fn bones(&self) -> [Bone; 11] {
        let (h, t, o) = (self.tall, self.t, self.own);
        let w = 0.55 + 0.45 * self.wild;
        let wave = |fast: f32, off: f32| (t * fast + off + o * 2.4).sin();
        let ground = self.feet[1] - self.leap * h;
        let step = t * 2.2 + o;
        let bob = 0.022 * h * (step * 2.0).cos();
        let sway = 0.05 * h * wave(1.1, 0.0) * w;
        let hip = [self.feet[0] + sway, ground - 0.47 * h + bob + 0.03 * h * w];
        let lean = 0.2 * wave(1.1, 0.9) * w + 0.06 * wave(0.37, 2.0);
        let chest = [
            hip[0] + lean.sin() * 0.27 * h,
            hip[1] - lean.cos() * 0.27 * h,
        ];
        let nod = lean + 0.22 * wave(2.2, 0.4) * w;
        let head = [
            chest[0] + nod.sin() * 0.15 * h,
            chest[1] - nod.cos() * 0.15 * h,
        ];
        let mut bones = [(hip, chest, 0.062 * h, 0.075 * h); 11];
        bones[1] = (head, head, 0.066 * h, 0.066 * h);
        bones[2] = (chest, head, 0.032 * h, 0.03 * h);
        for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let at = k as f32 * 2.1;
            let shoulder = [
                chest[0] + side * 0.085 * h * lean.cos(),
                chest[1] + side * 0.085 * h * lean.sin(),
            ];
            // Arms go from hanging to over the head, on clocks that never meet again.
            let lift = 1.5 + 1.15 * wave(0.83, at) * w + 0.5 * wave(1.93, at * 1.7) * w;
            let bend = lift + 0.55 + 0.8 * wave(1.37, at + 1.0) * w;
            let lift = lift + 1.2 * (self.leap * 5.0).min(1.0);
            let elbow = add(shoulder, side * lift, 0.165 * h);
            let hand = add(elbow, side * bend.max(lift - 0.4), 0.16 * h);
            // One foot and then the other comes off the floor.
            let up = (step + k as f32 * std::f32::consts::PI).sin().max(0.0);
            let tuck = (self.leap * 4.0).min(1.0) * 0.07;
            let foot = [
                self.feet[0] + side * (0.095 + 0.05 * wave(0.7, at)) * h + 0.03 * h * up * lean,
                ground - (0.012 + 0.085 * up * w + tuck) * h,
            ];
            let hip = [hip[0] + side * 0.04 * h, hip[1]];
            let bent = knee(hip, foot, 0.245 * h, -side);
            let i = 3 + k * 4;
            bones[i] = (shoulder, elbow, 0.036 * h, 0.028 * h);
            bones[i + 1] = (elbow, hand, 0.027 * h, 0.022 * h);
            bones[i + 2] = (hip, bent, 0.05 * h, 0.036 * h);
            bones[i + 3] = (bent, foot, 0.034 * h, 0.026 * h);
        }
        bones
    }

    /// The box round it, in pixels: from and to.
    pub(super) fn span(&self) -> ([f32; 2], [f32; 2]) {
        let h = self.tall;
        let top = self.feet[1] - (1.18 + self.leap) * h;
        (
            [self.feet[0] - 0.6 * h, top],
            [self.feet[0] + 0.6 * h, self.feet[1] + 0.05 * h],
        )
    }

    /// Calls `put(cell, cover)` for each cell of a grid `cols` wide with cells `side` pixels
    /// that it covers some of.
    pub(super) fn stamp(
        &self,
        (cols, rows, side): (usize, usize, f32),
        mut put: impl FnMut(usize, f32),
    ) {
        let bones = self.bones();
        let (lo, hi) = self.span();
        let from = |v: f32| (v / side).floor().max(0.0) as usize;
        let to = |v: f32, n: usize| ((v / side).ceil().max(0.0) as usize).min(n);
        // Joints melt into one another over this far.
        let melt = 0.02 * self.tall;
        for y in from(lo[1])..to(hi[1], rows) {
            for x in from(lo[0])..to(hi[0], cols) {
                let p = [(x as f32 + 0.5) * side, (y as f32 + 0.5) * side];
                let mut d = f32::MAX;
                for (a, b, ra, rb) in &bones {
                    let ab = [b[0] - a[0], b[1] - a[1]];
                    let ap = [p[0] - a[0], p[1] - a[1]];
                    let len = ab[0] * ab[0] + ab[1] * ab[1];
                    let u = if len > 1e-6 {
                        ((ap[0] * ab[0] + ap[1] * ab[1]) / len).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let q = [ap[0] - ab[0] * u, ap[1] - ab[1] * u];
                    let e = q[0].hypot(q[1]) - (ra + (rb - ra) * u);
                    let k = (melt - (d - e).abs()).max(0.0) / melt;
                    d = d.min(e) - k * k * melt * 0.25;
                }
                let cover = (0.5 - d / side).clamp(0.0, 1.0);
                if cover > 0.0 {
                    put(y * cols + x, cover);
                }
            }
        }
    }
}
