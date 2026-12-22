//! A drawn room whose every place is known: flat faces seen by a camera and lit by a projector
//! beside it, for the tests of an outline's true shape.

use crate::scan::ScanData;
use lumap_core::geom::Vec2;
use lumap_vision::calib::directions::CameraIntrinsics;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::graycode::ScanStats;
use lumap_vision::{Gray, Rgba};

/// The camera's and the projector's picture.
pub const W: u32 = 640;
pub const H: u32 = 360;
/// How far down the camera looks, degrees.
const PITCH: f64 = 4.0;
/// Where the projector stands (metres right of, below and before the camera), and its throw.
const BESIDE: V3 = [0.35, 0.12, -0.2];
const THROW: f64 = 1.05;

type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn add(a: V3, b: V3, s: f64) -> V3 {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}

/// A flat face, in metres across and down from its middle.
pub struct Face {
    middle: V3,
    across: V3,
    down: V3,
    /// Half its width and height.
    half: [f64; 2],
    shade: u8,
    /// Darker boxes painted on it: left, top, right, bottom.
    marks: Vec<[f64; 4]>,
    /// A box that sends no light back, so the scan reads nothing there.
    unread: Option<[f64; 4]>,
}

fn within(b: &[f64; 4], x: f64, y: f64) -> bool {
    (b[0]..=b[2]).contains(&x) && (b[1]..=b[3]).contains(&y)
}

impl Face {
    /// A face at `middle`, turned `yaw` degrees away on its right, its top leaning `lean` degrees
    /// away from the camera.
    pub fn new(middle: V3, yaw: f64, lean: f64, half: [f64; 2], shade: u8) -> Self {
        let ((sy, cy), (sl, cl)) = (yaw.to_radians().sin_cos(), lean.to_radians().sin_cos());
        let (sp, cp) = PITCH.to_radians().sin_cos();
        // From the level room to a camera that looks down a little.
        let turn = |v: V3| [v[0], cp * v[1] - sp * v[2], sp * v[1] + cp * v[2]];
        Self {
            middle: turn(middle),
            across: turn([cy, 0.0, sy]),
            // The way down comes towards the camera, square to the way across.
            down: turn([sl * sy, cl, -sl * cy]),
            half,
            shade,
            marks: Vec::new(),
            unread: None,
        }
    }

    pub fn marked(mut self, marks: &[[f64; 4]]) -> Self {
        self.marks = marks.to_vec();
        self
    }

    pub fn unread(mut self, dark: [f64; 4]) -> Self {
        self.unread = Some(dark);
        self
    }

    fn at(&self, x: f64, y: f64) -> V3 {
        add(add(self.middle, self.across, x), self.down, y)
    }

    /// Where the ray from `from` along `ray` meets the face's plane: how far, and the place.
    fn meets(&self, from: V3, ray: V3) -> Option<(f64, f64, f64)> {
        let normal = cross(self.across, self.down);
        let far = dot(normal, add(self.middle, from, -1.0)) / dot(normal, ray);
        let there = add(add(from, ray, far), self.middle, -1.0);
        (far > 1e-6).then(|| (far, dot(there, self.across), dot(there, self.down)))
    }

    /// The projector's picture, 0 to 1, at a place on the face.
    pub fn lit_at(&self, x: f64, y: f64) -> Vec2 {
        let p = add(self.at(x, y), BESIDE, -1.0);
        Vec2::new(
            0.5 + THROW * p[0] / p[2],
            0.5 + THROW * p[1] / p[2] * f64::from(W) / f64::from(H),
        )
    }

    /// The place on the face that a point of the projector's picture lights.
    pub fn place(&self, p: Vec2) -> Vec2 {
        let ray = [
            (p.x - 0.5) / THROW,
            (p.y - 0.5) / THROW * f64::from(H) / f64::from(W),
            1.0,
        ];
        let (_, x, y) = self.meets(BESIDE, ray).unwrap();
        Vec2::new(x, y)
    }

    /// An outline on the face as the projector sees it.
    pub fn outline(&self, places: &[[f64; 2]]) -> Vec<Vec2> {
        places.iter().map(|[x, y]| self.lit_at(*x, *y)).collect()
    }
}

/// What a scan of `faces` gives.
pub fn scan(output: &str, faces: &[Face]) -> ScanData {
    let camera = CameraIntrinsics::guess(W, H);
    let seen = |x: u32, y: u32| {
        let ray = camera.ray(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
        faces
            .iter()
            .filter_map(|f| f.meets([0.0; 3], ray).map(|(far, x, y)| (far, f, x, y)))
            .filter(|(_, f, x, y)| x.abs() <= f.half[0] && y.abs() <= f.half[1])
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, f, x, y)| (f, x, y))
    };
    let white = Gray::from_fn(W, H, |x, y| {
        seen(x, y).map_or(20, |(f, x, y)| {
            if f.marks.iter().any(|m| within(m, x, y)) {
                50
            } else {
                f.shade
            }
        })
    });
    let proj: Vec<[f32; 2]> = (0..H)
        .flat_map(|y| (0..W).map(move |x| (x, y)))
        .map(|(x, y)| {
            seen(x, y)
                .filter(|(f, x, y)| !f.unread.as_ref().is_some_and(|b| within(b, *x, *y)))
                .map(|(f, x, y)| f.lit_at(x, y))
                .filter(|p| (0.0..1.0).contains(&p.x) && (0.0..1.0).contains(&p.y))
                .map_or([f32::NAN; 2], |p| {
                    [(p.x * f64::from(W)) as f32, (p.y * f64::from(H)) as f32]
                })
        })
        .collect();
    let corr = Correspondence {
        cam_w: W,
        cam_h: H,
        proj_w: W,
        proj_h: H,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    };
    let colour = Rgba::from_gray(&white);
    ScanData::build(
        output,
        std::env::temp_dir().join("lumap-drawn-room"),
        "cam",
        corr,
        white,
        Gray::new(W, H),
        &colour,
        &ScanStats::default(),
    )
}
