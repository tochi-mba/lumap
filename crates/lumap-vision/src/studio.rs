//! A deterministic synthetic room and camera for proving scans without hardware.
use crate::{Gray, Rgba};
use lumap_core::geom::{Homography, Vec2};
/// One planar room face in projector coordinates.
#[derive(Debug, Clone)]
pub struct Face {
    /// Planar polygon in projector coordinates.
    pub outline: Vec<Vec2>,
    /// Homography mapping projector pixels onto the simulated camera.
    pub to_camera: Homography,
    /// Surface reflectance albedo in `0..=1`.
    pub albedo: f64,
}
/// Projected room geometry; later faces occlude earlier ones.
#[derive(Debug, Clone)]
pub struct Room {
    /// Simulated projector width in pixels.
    pub proj_w: u32,
    /// Simulated projector height in pixels.
    pub proj_h: u32,
    /// Planar room faces ordered back-to-front by paint order.
    pub faces: Vec<Face>,
}
/// Synthetic camera properties.
#[derive(Debug, Clone, Copy)]
pub struct CameraModel {
    /// Sensor width in pixels.
    pub width: u32,
    /// Sensor height in pixels.
    pub height: u32,
    /// Optical blur standard deviation in pixels.
    pub blur: f64,
    /// Additive sensor noise standard deviation.
    pub noise: f64,
    /// Response curve gamma.
    pub gamma: f64,
    /// Ambient light floor in `0..=1`.
    pub ambient: f64,
    /// Edge vignette falloff strength.
    pub vignette: f64,
    /// Relative exposure multiplier applied to the scene before sensor clipping (default `1.0`).
    pub gain: f64,
    /// Deterministic noise PRNG seed.
    pub seed: u64,
}
impl Default for CameraModel {
    fn default() -> Self {
        Self {
            width: 640,
            height: 360,
            blur: 0.6,
            noise: 1.5,
            gamma: 1.0,
            ambient: 12.0,
            vignette: 0.12,
            gain: 1.0,
            seed: 1,
        }
    }
}
impl Room {
    /// A mildly keystoned wall filling most of the camera view.
    pub fn flat_wall(pw: u32, ph: u32, cw: u32, ch: u32) -> Self {
        let src = quad(0.0, 0.0, f64::from(pw), f64::from(ph));
        let dst = [
            Vec2::new(0.09 * f64::from(cw), 0.12 * f64::from(ch)),
            Vec2::new(0.91 * f64::from(cw), 0.08 * f64::from(ch)),
            Vec2::new(0.88 * f64::from(cw), 0.91 * f64::from(ch)),
            Vec2::new(0.12 * f64::from(cw), 0.88 * f64::from(ch)),
        ];
        Self {
            proj_w: pw,
            proj_h: ph,
            faces: vec![Face {
                outline: src.to_vec(),
                to_camera: Homography::from_points(src, dst)
                    .unwrap_or_else(|_| Homography::identity()),
                albedo: 0.82,
            }],
        }
    }
    /// A wall with three differently shaded box faces.
    pub fn box_on_wall(pw: u32, ph: u32, cw: u32, ch: u32) -> Self {
        let mut r = Self::flat_wall(pw, ph, cw, ch);
        let x = f64::from(pw) * 0.34;
        let y = f64::from(ph) * 0.3;
        let w = f64::from(pw) * 0.28;
        let h = f64::from(ph) * 0.38;
        for (dx, dy, a) in [
            (0.0, 0.0, 0.62),
            (w * 0.12, -h * 0.09, 0.9),
            (-w * 0.09, h * 0.08, 0.72),
        ] {
            let q = quad(x + dx, y + dy, w, h);
            let d = q.map(|p| {
                let mut camera = r.faces[0].to_camera.map(p).unwrap_or(p);
                camera.x += f64::from(cw) * (0.018 + 0.012 * (p.y - y) / h);
                camera.y -= f64::from(ch) * 0.009;
                camera
            });
            r.faces.push(Face {
                outline: q.to_vec(),
                to_camera: Homography::from_points(q, d).unwrap_or(r.faces[0].to_camera),
                albedo: a,
            });
        }
        r
    }
    /// A wall split into two planes at a vertical crease.
    pub fn bent_wall(pw: u32, ph: u32, cw: u32, ch: u32) -> Self {
        let mid = f64::from(pw) * 0.5;
        let left = [
            Vec2::new(0.0, 0.0),
            Vec2::new(mid, 0.0),
            Vec2::new(mid, f64::from(ph)),
            Vec2::new(0.0, f64::from(ph)),
        ];
        let right = [
            Vec2::new(mid, 0.0),
            Vec2::new(f64::from(pw), 0.0),
            Vec2::new(f64::from(pw), f64::from(ph)),
            Vec2::new(mid, f64::from(ph)),
        ];
        let lc = [
            Vec2::new(0.08 * f64::from(cw), 0.1 * f64::from(ch)),
            Vec2::new(0.52 * f64::from(cw), 0.18 * f64::from(ch)),
            Vec2::new(0.52 * f64::from(cw), 0.82 * f64::from(ch)),
            Vec2::new(0.1 * f64::from(cw), 0.9 * f64::from(ch)),
        ];
        let rc = [
            lc[1],
            Vec2::new(0.92 * f64::from(cw), 0.08 * f64::from(ch)),
            Vec2::new(0.9 * f64::from(cw), 0.92 * f64::from(ch)),
            lc[2],
        ];
        Self {
            proj_w: pw,
            proj_h: ph,
            faces: vec![
                Face {
                    outline: left.to_vec(),
                    to_camera: Homography::from_points(left, lc)
                        .unwrap_or_else(|_| Homography::identity()),
                    albedo: 0.78,
                },
                Face {
                    outline: right.to_vec(),
                    to_camera: Homography::from_points(right, rc)
                        .unwrap_or_else(|_| Homography::identity()),
                    albedo: 0.9,
                },
            ],
        }
    }
}
fn quad(x: f64, y: f64, w: f64, h: f64) -> [Vec2; 4] {
    [
        Vec2::new(x, y),
        Vec2::new(x + w, y),
        Vec2::new(x + w, y + h),
        Vec2::new(x, y + h),
    ]
}
fn inside(p: Vec2, poly: &[Vec2]) -> bool {
    let mut yes = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            yes = !yes;
        }
    }
    yes
}
/// Frontmost camera-visible face at pixel centre `c`, provided no closer face intercepts the
/// same projector ray (shadows it from the projector).
fn lit_face(room: &Room, c: Vec2) -> Option<(&Face, Vec2)> {
    let (idx, face, proj) = room.faces.iter().enumerate().rev().find_map(|(i, f)| {
        f.to_camera
            .unmap(c)
            .filter(|&p| inside(p, &f.outline))
            .map(|p| (i, f, p))
    })?;
    if room.faces[idx + 1..]
        .iter()
        .any(|front| inside(proj, &front.outline))
    {
        return None;
    }
    Some((face, proj))
}

/// Ground-truth projector point seen by a camera pixel.
pub fn truth(room: &Room, _cam: &CameraModel, cx: u32, cy: u32) -> Option<Vec2> {
    let c = Vec2::new(f64::from(cx) + 0.5, f64::from(cy) + 0.5);
    lit_face(room, c).map(|(_, p)| p)
}
/// Photographs projected greyscale light through the room geometry.
pub fn photograph(room: &Room, projected: &Gray, cam: &CameraModel) -> Rgba {
    photograph_numbered(room, projected, cam, 0)
}

/// Deterministic per-photo auto-exposure gain in `0.5..=2.0` for synthetic exposure tests.
#[must_use]
pub fn photo_gain(seed: u64, number: u64) -> f64 {
    let mut x = seed ^ number.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0xbf58_476d_1ce4_e5b9;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    let u = (x >> 11) as f64 / (u64::MAX >> 11) as f64;
    0.5 + 1.5 * u
}

/// Give successive exposures independent, reproducible sensor noise.
pub fn photograph_numbered(room: &Room, projected: &Gray, cam: &CameraModel, number: u64) -> Rgba {
    let raw = Rgba::from_fn(cam.width, cam.height, |x, y| {
        let c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
        let Some((f, p)) = lit_face(room, c) else {
            let v = (cam.ambient * cam.gain).clamp(0.0, 255.0) as u8;
            return [v, v, v, 255];
        };
        let light = projected.sample(p.x, p.y) / 255.0;
        let nx = (c.x / f64::from(cam.width) - 0.5) * 2.0;
        let ny = (c.y / f64::from(cam.height) - 0.5) * 2.0;
        let vig = (1.0 - cam.vignette * (nx * nx + ny * ny)).max(0.0);
        let mut seed = cam.seed
            ^ number.wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ u64::from(x).wrapping_mul(0x9e37_79b9)
            ^ u64::from(y).wrapping_mul(0x85eb_ca6b);
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let noise = ((seed >> 11) as f64 / (u64::MAX >> 11) as f64 - 0.5) * 2.0 * cam.noise;
        let signal = cam.ambient + 255.0 * (light * f.albedo).powf(1.0 / cam.gamma.max(0.1)) * vig;
        let v = (signal * cam.gain + noise).clamp(0.0, 255.0) as u8;
        [v, v, v, 255]
    });
    blur(&raw, cam.blur)
}

/// A small separable box blur models projector focus and camera optics. Fractional radii blend
/// the sharp and blurred images, so the default 0.6 is meaningfully different from both.
fn blur(image: &Rgba, radius: f64) -> Rgba {
    let whole = radius.ceil() as i32;
    if whole <= 0 {
        return image.clone();
    }
    let mut out = Rgba::new(image.width, image.height);
    let mix = radius.clamp(0.0, 1.0);
    for y in 0..image.height {
        for x in 0..image.width {
            let mut sum = [0u32; 3];
            let mut n = 0u32;
            for yy in (y as i32 - whole)..=(y as i32 + whole) {
                for xx in (x as i32 - whole)..=(x as i32 + whole) {
                    if xx >= 0 && yy >= 0 && xx < image.width as i32 && yy < image.height as i32 {
                        let i = (yy as usize * image.width as usize + xx as usize) * 4;
                        for (c, total) in sum.iter_mut().enumerate() {
                            *total += u32::from(image.data[i + c]);
                        }
                        n += 1;
                    }
                }
            }
            let i = (y as usize * image.width as usize + x as usize) * 4;
            for (c, &total) in sum.iter().enumerate() {
                let average = f64::from(total) / f64::from(n);
                out.data[i + c] =
                    ((1.0 - mix) * f64::from(image.data[i + c]) + mix * average).round() as u8;
            }
            out.data[i + 3] = 255;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photograph_numbered_produces_distinct_deterministic_noise() {
        let (pw, ph, cw, ch) = (64, 36, 64, 36);
        let room = Room::flat_wall(pw, ph, cw, ch);
        let white = Gray::from_fn(pw, ph, |_, _| 255);
        let cam = CameraModel {
            width: cw,
            height: ch,
            blur: 0.0,
            noise: 6.0,
            seed: 42,
            ..Default::default()
        };
        let shot0 = photograph_numbered(&room, &white, &cam, 0);
        let shot1_a = photograph_numbered(&room, &white, &cam, 1);
        let shot1_b = photograph_numbered(&room, &white, &cam, 1);
        let shot2 = photograph_numbered(&room, &white, &cam, 2);
        assert_eq!(
            shot1_a.data, shot1_b.data,
            "same photo number must be deterministic"
        );
        assert_ne!(
            shot0.data, shot1_a.data,
            "photo 0 and 1 must have distinct noise"
        );
        assert_ne!(
            shot1_a.data, shot2.data,
            "photo 1 and 2 must have distinct noise"
        );
    }

    #[test]
    fn box_on_wall_gives_box_faces_distinct_plane_from_background_wall() {
        let (pw, ph, cw, ch) = (640, 360, 640, 360);
        let room = Room::box_on_wall(pw, ph, cw, ch);
        assert_eq!(room.faces.len(), 4);
        let wall = &room.faces[0];
        for (idx, face) in room.faces.iter().enumerate().skip(1) {
            assert_ne!(
                face.to_camera, wall.to_camera,
                "box face {idx} must have its own homography"
            );
            let Some(p) = face.outline.first().copied() else {
                panic!("box face {idx} missing outline corner");
            };
            let (Some(wall_cam), Some(box_cam)) = (wall.to_camera.map(p), face.to_camera.map(p))
            else {
                panic!("corner {p:?} failed to map for face {idx}");
            };
            assert!(
                wall_cam.distance(box_cam) > 1.0,
                "box face {idx} corner {p:?} stayed on wall plane: {wall_cam:?} vs {box_cam:?}"
            );
        }
    }

    #[test]
    fn random_per_photo_gain_matches_fixed_exposure_decode() {
        use crate::graycode::{DecodeSettings, Decoder, GrayCode};
        let (pw, ph, cw, ch) = (128, 72, 256, 144);
        let code = GrayCode::new(pw, ph);

        for (with_anchor, ambient) in [(true, 26.0), (false, 12.0)] {
            let mut room = Room::box_on_wall(pw, ph, cw, ch);
            for f in &mut room.faces {
                f.albedo *= 0.42;
            }
            let base_cam = CameraModel {
                width: cw,
                height: ch,
                ambient,
                noise: 1.0,
                blur: 0.4,
                seed: if with_anchor { 7 } else { 19 },
                ..Default::default()
            };

            let run = |random_gain: bool| {
                let mut dec = Decoder::new(&code, cw, ch);
                for (i, frame) in code.frames().iter().enumerate() {
                    let mut cam = base_cam;
                    if random_gain {
                        cam.gain = photo_gain(base_cam.seed, i as u64);
                    }
                    let shot = Gray::from_rgba(&photograph_numbered(
                        &room,
                        &code.render(frame),
                        &cam,
                        i as u64,
                    ));
                    dec.add(i, &shot);
                }
                dec.finish(&DecodeSettings::default())
            };

            let fixed = run(false);
            let varied = run(true);
            assert!(
                (varied.stats.valid_fraction - fixed.stats.valid_fraction).abs() <= 0.01,
                "anchor={with_anchor}: fixed={:.4}, varied={:.4}",
                fixed.stats.valid_fraction,
                varied.stats.valid_fraction
            );

            let mut decoded = 0usize;
            let mut bad = 0usize;
            for y in 0..ch {
                for x in 0..cw {
                    if let Some(got) = varied.correspondence.get(x, y) {
                        decoded += 1;
                        if let Some(t) = truth(&room, &base_cam, x, y) {
                            if got.distance(t) > 8.0 {
                                bad += 1;
                            }
                        }
                    }
                }
            }
            let bad_frac = bad as f64 / decoded.max(1) as f64;
            assert!(
                bad_frac <= 0.001,
                "anchor={with_anchor}: {bad}/{decoded} ({:.3}%) > 8 px off",
                bad_frac * 100.0
            );
        }
    }
}
