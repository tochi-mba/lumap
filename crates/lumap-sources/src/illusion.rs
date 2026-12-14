//! 3D illusion source: an [`IllusionShape`] (`Globe`, `BoxHole`, `Sprite3d`) drawn the way one
//! [`IllusionViewpoint`] sees it standing off the wall, then laid into the projector's picture
//! through that viewpoint's fitted homography.
//!
//! The viewer is a pinhole eye 1.2 view heights from the wall, looking at the middle of a
//! 16:9 view. Everything is measured on the wall in view heights from that middle, so a ball is
//! round to the viewer whatever the picture's shape. `depth` (the third number of the
//! position) is how far the object stands from the eye as a share of the wall's distance:
//! under one it floats in front of the wall, bigger and further from the middle of the view;
//! over one it sits behind the wall, smaller and nearer the middle. For the hole it is how deep
//! the hole goes, in mouth widths.
//!
//! Pictures are straight alpha with a one pixel soft edge. A shape that does not turn is drawn
//! once and is not live.

use crate::phase::Phase;
use crate::{Frame, FrameSource};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::illusion::{IllusionConfig, IllusionShape, IllusionViewpoint};
use lumap_core::project::{Project, SourceKind};
use std::f64::consts::{FRAC_1_SQRT_2, PI};
use std::sync::Arc;

/// Width of the picture, in pixels: 16:9, and fine enough for a one pixel soft edge to read as
/// a clean line on the wall.
pub const ILLUSION_W: u32 = 768;
/// Height of the picture, in pixels.
pub const ILLUSION_H: u32 = 432;
/// Pictures a second while a shape turns.
pub const ILLUSION_FPS: f64 = 30.0;

/// The view's width over its height.
const VIEW_ASPECT: f64 = 16.0 / 9.0;
/// How far the eye is from the wall, in view heights: a 45 degree view, like a phone camera's.
const EYE: f64 = 1.2;
/// The slowest spin, radians a second, that counts as turning.
const STILL: f32 = 0.01;
/// Towards the light: the upper left, on the viewer's side of the wall.
const TO_LIGHT: [f64; 3] = [-0.45, -0.55, -0.70];
/// Half the width of a globe's meridians and parallels, radians on the ball.
const BAND_HALF: f64 = 0.022;
/// A sprite's three sheets, front to back: how far each stands from the eye, as a share of the
/// sprite's own depth. Off the middle of the view they slide apart.
const SHEETS: [f64; 3] = [0.82, 1.0, 1.22];

/// [`FrameSource`] drawing 3D illusion geometry for one viewpoint.
pub struct IllusionSource {
    config: IllusionConfig,
    viewpoints: Vec<IllusionViewpoint>,
    /// How far the shape has turned, carried on smoothly when its spin changes.
    phase: Phase,
    /// The picture last drawn, and which one it was.
    cached: Option<(i64, Arc<Frame>)>,
}

impl IllusionSource {
    /// Creates an illusion source with no viewpoints loaded yet (populated on `configure_project`).
    #[must_use]
    pub fn new(config: IllusionConfig) -> Self {
        Self::with_viewpoints(config, Vec::new())
    }

    /// Creates an illusion source with explicit viewpoint calibrations (handy in headless tests).
    #[must_use]
    pub fn with_viewpoints(config: IllusionConfig, viewpoints: Vec<IllusionViewpoint>) -> Self {
        Self {
            phase: Phase::new(config.spin_speed),
            config,
            viewpoints,
            cached: None,
        }
    }

    /// Which picture instant `t` shows: one every [`ILLUSION_FPS`]th of a second while the
    /// shape turns, and only ever the first while it does not.
    fn slot(&self, t: f64) -> i64 {
        if turns(&self.config) {
            (t * ILLUSION_FPS).floor() as i64
        } else {
            0
        }
    }
}

/// True when the picture changes as time passes: a globe or a sprite that spins. A hole in the
/// wall never does.
fn turns(cfg: &IllusionConfig) -> bool {
    cfg.shape != IllusionShape::BoxHole && cfg.spin_speed.abs() > STILL
}

impl FrameSource for IllusionSource {
    fn is_live(&self) -> bool {
        turns(&self.config)
    }

    fn rests(&self) -> bool {
        true
    }

    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::Illusion(cfg) = kind {
            if &self.config != cfg {
                self.phase.set_speed(cfg.spin_speed);
                self.config = cfg.clone();
                self.cached = None;
            }
        }
    }

    fn configure_project(&mut self, project: &Project) {
        if self.viewpoints != project.viewpoints {
            self.viewpoints.clone_from(&project.viewpoints);
            self.cached = None;
        }
    }

    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.phase.saw(t);
        let slot = self.slot(t);
        if let Some((drawn, frame)) = &self.cached {
            if *drawn == slot {
                return Some(Arc::clone(frame));
            }
        }
        // Drawn for the slot's own instant, so the picture does not depend on when in the slot
        // it was asked for.
        let at = slot as f64 / ILLUSION_FPS;
        let vp = self
            .viewpoints
            .iter()
            .find(|v| v.id == self.config.viewpoint);
        // A shape that has stopped keeps the angle it stopped at.
        let frame = Arc::new(render_illusion(&self.config, vp, self.phase.peek(at)));
        self.cached = Some((slot, Arc::clone(&frame)));
        Some(frame)
    }
}

/// One illusion as its viewer measures it: lengths in view heights on the wall, from the middle
/// of the view, across and down.
#[derive(Debug, Clone, Copy)]
struct Scene {
    /// Where the object is fixed to the wall.
    anchor: [f64; 2],
    /// Its size.
    radius: f64,
    /// How far it stands from the eye, as a share of the wall's distance.
    depth: f64,
    /// One picture pixel, on the wall.
    px: f64,
    /// How far it has turned, radians.
    turn: f64,
    /// Its colour.
    tint: [f64; 3],
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let len = dot(a, a).sqrt().max(1e-12);
    [a[0] / len, a[1] / len, a[2] / len]
}

/// `along * ray - centre`: from a ball's centre to a point on the eye's ray.
fn from_centre(ray: [f64; 3], along: f64, centre: [f64; 3]) -> [f64; 3] {
    [
        along * ray[0] - centre[0],
        along * ray[1] - centre[1],
        along * ray[2] - centre[2],
    ]
}

/// The colour (straight) and cover of a lit, banded ball seen through wall point `q`.
///
/// The ball keeps its place across the wall and moves along the wall's normal with `depth`, so
/// the eye's own perspective gives it its size and its place in the view.
fn globe(s: &Scene, q: [f64; 2]) -> [f64; 4] {
    let radius = s.radius;
    // Never so near that the eye is inside it.
    let away = (EYE * s.depth).max(radius * 1.25);
    let centre = [s.anchor[0], s.anchor[1], away];
    let ray = unit([q[0], q[1], EYE]);
    let along = dot(centre, ray);
    if along <= 0.0 {
        return [0.0; 4];
    }
    let foot = from_centre(ray, along, centre);
    let miss = dot(foot, foot).sqrt();
    // One picture pixel is this wide where the ball is.
    let grain = s.px * away / EYE;
    let cover = ((radius - miss) / grain + 0.5).clamp(0.0, 1.0);
    if cover <= 0.0 {
        return [0.0; 4];
    }
    let inside = (radius * radius - miss * miss).max(0.0).sqrt();
    let normal = unit(from_centre(ray, along - inside, centre));

    let light = unit(TO_LIGHT);
    let lit = dot(normal, light).max(0.0);
    let halfway = unit([light[0] - ray[0], light[1] - ray[1], light[2] - ray[2]]);
    let shine = dot(normal, halfway).max(0.0).powi(40) * 0.45;

    // Meridians and parallels, turning about the upright axis.
    let lon = normal[0].atan2(-normal[2]) + s.turn;
    let lat = normal[1].clamp(-1.0, 1.0).asin();
    let fine = (grain / radius).max(1e-4);
    let band = |angle: f64, every: f64, stretch: f64| {
        let off = ((angle / every + 0.5).rem_euclid(1.0) - 0.5).abs() * every * stretch;
        ((BAND_HALF - off) / fine + 0.5).clamp(0.0, 1.0)
    };
    let bands = band(lon, PI / 6.0, lat.cos()).max(band(lat, PI / 8.0, 1.0));
    let shade = (0.16 + 0.84 * lit) * (0.78 + 0.5 * bands);
    [
        (s.tint[0] * shade + shine).min(1.0),
        (s.tint[1] * shade + shine).min(1.0),
        (s.tint[2] * shade + shine).min(1.0),
        cover,
    ]
}

/// The five inner faces of a hole in the wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    Back,
    Left,
    Right,
    Ceiling,
    Floor,
}

impl Face {
    /// How much of the light reaches the face: it falls in from the upper left, so the floor
    /// and the right wall catch it and the ceiling and the left wall stand in shade.
    const fn light(self) -> f64 {
        match self {
            Self::Back => 0.78,
            Self::Floor => 0.66,
            Self::Right => 0.56,
            Self::Left => 0.34,
            Self::Ceiling => 0.24,
        }
    }
}

/// Where the eye's ray through wall point `q` lands inside the hole: the face, how far into
/// the wall, and how far from the nearest edge between two faces as that distance shows on the
/// wall (all in view heights).
///
/// The hole's mouth is a square of half-width `radius` on the wall and its sides run straight
/// back, `depth` mouth widths deep. The ray is followed past the wall to whichever comes
/// first, a side or the back, so the four edges between the sides run from the mouth's corners
/// to the back's corners along the lines the eye really sees: towards the middle of its view.
fn cavity(s: &Scene, q: [f64; 2]) -> (Face, f64, f64) {
    let half = s.radius;
    let recess = 2.0 * half * s.depth;
    // How many times further than the wall the ray meets the side it is heading for.
    let reach = |at: f64, centre: f64| {
        if at > 1e-12 {
            ((centre + half) / at).max(1.0)
        } else if at < -1e-12 {
            ((centre - half) / at).max(1.0)
        } else {
            f64::INFINITY
        }
    };
    let (across, down) = (reach(q[0], s.anchor[0]), reach(q[1], s.anchor[1]));
    let mut far = 1.0 + recess / EYE;
    let mut face = Face::Back;
    if across < far {
        far = across;
        face = if q[0] > 0.0 { Face::Right } else { Face::Left };
    }
    if down < far {
        far = down;
        face = if q[1] > 0.0 {
            Face::Floor
        } else {
            Face::Ceiling
        };
    }
    let from_x = half - (q[0] * far - s.anchor[0]).abs();
    let from_y = half - (q[1] * far - s.anchor[1]).abs();
    let into = EYE * (far - 1.0);
    let edge = match face {
        Face::Back => from_x.min(from_y),
        Face::Left | Face::Right => from_y.min(recess - into),
        Face::Ceiling | Face::Floor => from_x.min(recess - into),
    };
    (face, into, edge.max(0.0) / far)
}

/// The colour (straight) and cover of a hole in the wall seen through wall point `q`: each
/// face under its own light, darker the deeper it goes, with the edges between faces picked
/// out.
fn box_hole(s: &Scene, q: [f64; 2]) -> [f64; 4] {
    let outside = (q[0] - s.anchor[0]).abs().max((q[1] - s.anchor[1]).abs()) - s.radius;
    let cover = (0.5 - outside / s.px).clamp(0.0, 1.0);
    if cover <= 0.0 {
        return [0.0; 4];
    }
    let (face, into, edge) = cavity(s, q);
    let fall = 1.0 / (1.0 + 0.9 * into / (2.0 * s.radius));
    let line = (1.5 - edge / s.px).clamp(0.0, 1.0);
    let shade = (face.light() * fall + line * (0.35 * fall + 0.08)).min(1.0);
    [
        s.tint[0] * shade,
        s.tint[1] * shade,
        s.tint[2] * shade,
        cover,
    ]
}

/// `colour` mixed `share` of the way to white.
fn lighten(colour: [f64; 3], share: f64) -> [f64; 3] {
    colour.map(|c| c + (1.0 - c) * share)
}

/// The colour (straight) and cover of a floating sprite seen through wall point `q`: a turning
/// diamond in front, a ring at the sprite's own depth and a soft halo behind, each sheet at its
/// own distance from the eye and laid over the ones behind it.
fn sprite(s: &Scene, q: [f64; 2]) -> [f64; 4] {
    let mut rgb = [0.0; 3];
    let mut alpha = 0.0;
    for (i, sheet) in SHEETS.into_iter().enumerate() {
        // How much bigger than on the wall the sheet looks, and so how far from the middle.
        let near = 1.0 / (s.depth * sheet);
        let size = s.radius * near;
        let x = (q[0] - s.anchor[0] * near) / size;
        let y = (q[1] - s.anchor[1] * near) / size;
        let fine = s.px / size;
        let soft = |outside: f64| (0.5 - outside / fine).clamp(0.0, 1.0);
        let (colour, cover) = match i {
            0 => {
                let (sin, cos) = s.turn.sin_cos();
                let (u, v) = (x * cos + y * sin, y * cos - x * sin);
                let outside = (u.abs() + v.abs() - 0.42) * FRAC_1_SQRT_2;
                (lighten(s.tint, 0.7), soft(outside))
            }
            1 => {
                let outside = (x.hypot(y) - 0.68).abs() - 0.06;
                (lighten(s.tint, 0.25), 0.9 * soft(outside))
            }
            _ => (s.tint, 0.6 * (1.0 - x.hypot(y)).max(0.0).powi(2)),
        };
        let add = (1.0 - alpha) * cover;
        for (sum, c) in rgb.iter_mut().zip(colour) {
            *sum += add * c;
        }
        alpha += add;
    }
    if alpha <= 0.0 {
        return [0.0; 4];
    }
    // Straight alpha: the colour is the sheets' own, however faint the pixel.
    [rgb[0] / alpha, rgb[1] / alpha, rgb[2] / alpha, alpha]
}

/// The size of one picture pixel on the wall as the viewer measures it, where the object is.
fn pixel_on_wall(homography: Option<&Homography>, anchor: Vec2) -> f64 {
    let flat = 1.0 / f64::from(ILLUSION_H);
    let Some((h, at)) = homography.and_then(|h| Some((h, h.map(anchor)?))) else {
        return flat;
    };
    let step = |dx: f64, dy: f64| {
        h.unmap(Vec2::new(at.x + dx, at.y + dy)).map_or(flat, |v| {
            ((v.x - anchor.x) * VIEW_ASPECT).hypot(v.y - anchor.y)
        })
    };
    let px = step(1.0 / f64::from(ILLUSION_W), 0.0).max(step(0.0, flat));
    if px.is_finite() {
        px.clamp(flat * 0.02, flat * 50.0)
    } else {
        flat
    }
}

fn to_byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The picture of `cfg` turned `turn` radians: each pixel of the projector's picture is taken back into
/// the viewpoint's view (as it is, with no viewpoint) and asked what the viewer sees there.
fn render_illusion(
    cfg: &IllusionConfig,
    viewpoint: Option<&IllusionViewpoint>,
    turn: f64,
) -> Frame {
    let homography = viewpoint.and_then(IllusionViewpoint::homography);
    let on_wall = |v: Vec2| [(v.x - 0.5) * VIEW_ASPECT, v.y - 0.5];
    let anchor = Vec2::new(
        f64::from(cfg.position[0].clamp(0.0, 1.0)),
        f64::from(cfg.position[1].clamp(0.0, 1.0)),
    );
    let scene = Scene {
        anchor: on_wall(anchor),
        radius: f64::from(cfg.radius.clamp(0.04, 0.45)),
        depth: f64::from(cfg.position[2].clamp(0.2, 2.0)),
        px: pixel_on_wall(homography.as_ref(), anchor),
        turn,
        tint: [
            f64::from(cfg.color[0].clamp(0.0, 1.0)),
            f64::from(cfg.color[1].clamp(0.0, 1.0)),
            f64::from(cfg.color[2].clamp(0.0, 1.0)),
        ],
    };
    let opacity = f64::from(cfg.color[3].clamp(0.0, 1.0));
    let shape = cfg.shape;
    Frame::from_fn_scoped(ILLUSION_W, ILLUSION_H, |px, py| {
        let in_picture = Vec2::new(
            (f64::from(px) + 0.5) / f64::from(ILLUSION_W),
            (f64::from(py) + 0.5) / f64::from(ILLUSION_H),
        );
        let in_view = homography
            .as_ref()
            .and_then(|h| h.unmap(in_picture))
            .unwrap_or(in_picture);
        let q = on_wall(in_view);
        let [r, g, b, cover] = match shape {
            IllusionShape::Globe => globe(&scene, q),
            IllusionShape::BoxHole => box_hole(&scene, q),
            IllusionShape::Sprite3d => sprite(&scene, q),
        };
        let alpha = cover * opacity;
        if alpha <= 0.0 {
            return [0, 0, 0, 0];
        }
        [to_byte(r), to_byte(g), to_byte(b), to_byte(alpha)]
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn viewpoint(id: &str, left: f64) -> IllusionViewpoint {
        IllusionViewpoint {
            id: id.into(),
            name: id.into(),
            pairs: vec![
                ([0.0, 0.0], [left, 0.1]),
                ([1.0, 0.0], [left + 0.4, 0.1]),
                ([1.0, 1.0], [left + 0.4, 0.9]),
                ([0.0, 1.0], [left, 0.9]),
            ],
            white_ref: None,
            black_ref: None,
            camera_id: None,
            azimuth_deg: None,
        }
    }

    fn config(shape: IllusionShape, position: [f32; 3], spin_speed: f32) -> IllusionConfig {
        IllusionConfig {
            shape,
            position,
            spin_speed,
            ..Default::default()
        }
    }

    fn draw(cfg: IllusionConfig) -> Arc<Frame> {
        IllusionSource::new(cfg).frame(0.0).unwrap()
    }

    fn alpha(frame: &Frame, x: u32, y: u32) -> u8 {
        frame.rgba[((y * frame.width + x) * 4 + 3) as usize]
    }

    /// Left, top, right and bottom of the pixels at least half covered, and how many there are.
    fn solid(frame: &Frame) -> ([u32; 4], usize) {
        let mut bounds = [u32::MAX, u32::MAX, 0, 0];
        let mut count = 0;
        for y in 0..frame.height {
            for x in 0..frame.width {
                if alpha(frame, x, y) >= 128 {
                    bounds = [
                        bounds[0].min(x),
                        bounds[1].min(y),
                        bounds[2].max(x),
                        bounds[3].max(y),
                    ];
                    count += 1;
                }
            }
        }
        (bounds, count)
    }

    fn scene(anchor: [f64; 2], depth: f64) -> Scene {
        Scene {
            anchor,
            radius: 0.2,
            depth,
            px: 1.0 / 432.0,
            turn: 0.0,
            tint: [0.32, 0.78, 1.0],
        }
    }

    #[test]
    fn two_viewpoints_project_globe_to_distinct_projector_regions() {
        let vp_a = viewpoint("doorway", 0.05);
        let vp_b = viewpoint("sofa", 0.55);
        let mut src_a = IllusionSource::with_viewpoints(
            IllusionConfig {
                viewpoint: "doorway".into(),
                shape: IllusionShape::Globe,
                ..Default::default()
            },
            vec![vp_a, vp_b.clone()],
        );
        let fa = src_a.frame(0.0).unwrap();
        let mut src_b = IllusionSource::with_viewpoints(
            IllusionConfig {
                viewpoint: "sofa".into(),
                shape: IllusionShape::Globe,
                ..Default::default()
            },
            vec![vp_b],
        );
        let fb = src_b.frame(0.0).unwrap();

        let left_lit = fa
            .rgba
            .chunks_exact(4)
            .enumerate()
            .filter(|(i, p)| (*i as u32 % fa.width) < fa.width / 2 && p[3] > 200)
            .count();
        let right_lit = fb
            .rgba
            .chunks_exact(4)
            .enumerate()
            .filter(|(i, p)| (*i as u32 % fb.width) >= fb.width / 2 && p[3] > 200)
            .count();
        assert!(left_lit > 200 && right_lit > 200);
        assert_ne!(fa.rgba, fb.rgba);
        // Nothing of the doorway's globe strays into the sofa's half, or the other way.
        let (a, _) = solid(&fa);
        let (b, _) = solid(&fb);
        assert!(a[2] < fa.width / 2 && b[0] >= fb.width / 2, "{a:?} {b:?}");
    }

    #[test]
    fn a_globe_is_round_on_the_wide_picture_and_its_edge_is_soft() {
        let frame = draw(config(IllusionShape::Globe, [0.5, 0.5, 1.0], 0.0));
        assert_eq!((frame.width, frame.height), (768, 432));
        let ([left, top, right, bottom], _) = solid(&frame);
        let (wide, tall) = (right - left + 1, bottom - top + 1);
        // A ball 0.22 view heights in radius seen from 1.2 away: 194 pixels each way, where the
        // stretched picture made it 169 by 95.
        assert!(wide.abs_diff(tall) <= 1, "{wide} by {tall}");
        assert!((190..=198).contains(&wide), "{wide}");
        // In the middle of the picture.
        assert!((left + right).abs_diff(767) <= 1 && (top + bottom).abs_diff(431) <= 1);
        let soft = frame
            .rgba
            .chunks_exact(4)
            .filter(|p| p[3] > 0 && p[3] < 255)
            .count();
        assert!(soft > 200, "{soft} soft edge pixels");
        // Lit from the upper left: brighter there than at the lower right.
        let blue = |x: u32, y: u32| frame.rgba[((y * frame.width + x) * 4 + 2) as usize];
        assert!(blue(384 - 40, 216 - 45) > blue(384 + 55, 216 + 60));
    }

    #[test]
    fn depth_brings_a_globe_nearer_and_moves_it_across_the_view() {
        let size =
            |depth: f32| solid(&draw(config(IllusionShape::Globe, [0.5, 0.5, depth], 0.0))).1;
        let (near, wall, far) = (size(0.5), size(1.0), size(2.0));
        assert!(near > 3 * wall && wall > 3 * far, "{near} {wall} {far}");

        // Off the middle of the view, a globe behind the wall is seen nearer the middle.
        let middle = |depth: f32| {
            let ([left, _, right, _], _) =
                solid(&draw(config(IllusionShape::Globe, [0.7, 0.5, depth], 0.0)));
            u32::midpoint(left, right)
        };
        let (on_wall, behind) = (middle(1.0), middle(2.0));
        assert!(
            behind + 40 < on_wall && behind > 384 + 40,
            "{on_wall} {behind}"
        );
    }

    #[test]
    fn a_deeper_hole_has_a_smaller_back_and_edges_that_run_to_its_corners() {
        let backs = |depth: f64| {
            (-30..=30)
                .filter(|&i| {
                    cavity(&scene([0.0, 0.0], depth), [f64::from(i) * 0.01, 0.0]).0 == Face::Back
                })
                .count()
        };
        // The back is 0.2 * 1.2 / (1.2 + 0.4 * depth) either side of the middle: 0.171, then
        // 0.133.
        assert_eq!((backs(0.5), backs(1.5)), (35, 27));

        let s = scene([0.0, 0.0], 1.0);
        let (face, into, edge) = cavity(&s, [0.19, 0.0]);
        assert_eq!(face, Face::Right);
        assert!((into - 1.2 * (0.2 / 0.19 - 1.0)).abs() < 1e-9, "{into}");
        assert!(edge > 0.1, "{edge}");
        assert_eq!(cavity(&s, [-0.19, 0.0]).0, Face::Left);
        assert_eq!(cavity(&s, [0.0, 0.19]).0, Face::Floor);
        assert_eq!(cavity(&s, [0.0, -0.19]).0, Face::Ceiling);
        assert_eq!(cavity(&s, [0.0, 0.0]).0, Face::Back);
        // From the mouth's corner (0.2, 0.2) to the back's (0.15, 0.15), the edge between two
        // sides: every point of that line is on it, and a point beside it is not.
        for t in [0.16, 0.175, 0.19] {
            assert!(cavity(&s, [t, t]).2 < 1e-9, "{t}");
            assert!(cavity(&s, [t, -t]).2 < 1e-9, "{t}");
            assert!(cavity(&s, [t, t - 0.03]).2 > 0.01, "{t}");
        }
        // And the line is drawn: brighter than the wall beside it.
        assert!(box_hole(&s, [0.175, 0.175])[2] > box_hole(&s, [0.175, 0.145])[2] + 0.1);
        // Outside the mouth there is nothing.
        assert_eq!(box_hole(&s, [0.21, 0.0]), [0.0; 4]);
    }

    #[test]
    fn a_hole_is_square_holds_still_and_goes_darker_with_depth() {
        let shallow = draw(config(IllusionShape::BoxHole, [0.5, 0.5, 0.5], 0.65));
        let deep = draw(config(IllusionShape::BoxHole, [0.5, 0.5, 2.0], 0.65));
        let ([left, top, right, bottom], _) = solid(&shallow);
        let (wide, tall) = (right - left + 1, bottom - top + 1);
        assert!(
            wide.abs_diff(tall) <= 1 && (188..=192).contains(&wide),
            "{wide} by {tall}"
        );
        assert_eq!(alpha(&shallow, 10, 10), 0);
        assert_eq!(
            (alpha(&shallow, 384, 216), alpha(&deep, 384, 216)),
            (255, 255)
        );
        let blue = |f: &Frame| f.rgba[((216 * f.width + 384) * 4 + 2) as usize];
        assert!(
            blue(&shallow) > blue(&deep) + 40,
            "{} {}",
            blue(&shallow),
            blue(&deep)
        );

        // Its spin setting turns nothing, so it is not live and is drawn once.
        let mut src = IllusionSource::new(config(IllusionShape::BoxHole, [0.5, 0.5, 1.0], 2.0));
        assert!(!src.is_live() && src.rests());
        let first = src.frame(0.0).unwrap();
        assert!(Arc::ptr_eq(&first, &src.frame(7.3).unwrap()));
    }

    #[test]
    fn a_sprite_keeps_its_colour_where_it_is_faint_and_its_sheets_slide_apart() {
        // Between the diamond and the ring only the halo shows, faintly, in the sprite's own
        // colour: not darkened a second time by its own faintness.
        let frame = draw(config(IllusionShape::Sprite3d, [0.5, 0.5, 1.0], 0.0));
        let at = ((216 + 32) * frame.width + 384 + 32) as usize * 4;
        let pixel = &frame.rgba[at..at + 4];
        assert!((5..=80).contains(&pixel[3]), "{pixel:?}");
        assert!(pixel[2] >= 250 && pixel[1] > pixel[0], "{pixel:?}");

        // In the middle of the view the sheets sit on one another.
        let centred = scene([0.0, 0.0], 1.0);
        assert_eq!(
            sprite(&centred, [0.16, 0.0])[3],
            sprite(&centred, [-0.16, 0.0])[3]
        );
        // To the right of it the near sheet reaches further right than the ring behind it,
        // and leaves the ring's left side clear.
        let right = scene([0.3, 0.0], 1.0);
        assert!(sprite(&right, [0.46, 0.0])[3] > 0.95);
        assert!(sprite(&right, [0.14, 0.0])[3] < 0.2);
        // Nearer the eye the whole sprite is bigger.
        assert!(sprite(&scene([0.0, 0.0], 0.5), [0.27, 0.0])[3] > 0.85);
        assert_eq!(sprite(&centred, [0.27, 0.0]), [0.0; 4]);
    }

    #[test]
    fn only_a_turning_shape_is_live_and_a_still_one_is_drawn_once() {
        let live =
            |shape, spin| IllusionSource::new(config(shape, [0.5, 0.5, 1.0], spin)).is_live();
        assert!(!live(IllusionShape::Globe, 0.0));
        assert!(!live(IllusionShape::Sprite3d, 0.0));
        assert!(!live(IllusionShape::BoxHole, 2.0));
        assert!(live(IllusionShape::Globe, 0.65));
        assert!(live(IllusionShape::Sprite3d, -1.0));

        let mut still = IllusionSource::new(config(IllusionShape::Globe, [0.5, 0.5, 1.0], 0.0));
        let first = still.frame(0.0).unwrap();
        assert!(Arc::ptr_eq(&first, &still.frame(12.3).unwrap()));

        let mut turning = IllusionSource::new(config(IllusionShape::Globe, [0.5, 0.5, 1.0], 0.65));
        let first = turning.frame(0.0).unwrap();
        assert!(Arc::ptr_eq(&first, &turning.frame(0.01).unwrap()));
        let later = turning.frame(1.0).unwrap();
        assert_ne!(first.rgba, later.rgba);
        let mut spinning =
            IllusionSource::new(config(IllusionShape::Sprite3d, [0.5, 0.5, 1.0], 1.0));
        assert_ne!(
            spinning.frame(0.0).unwrap().rgba,
            spinning.frame(0.5).unwrap().rgba
        );
    }

    #[test]
    fn a_new_spin_turns_on_from_where_the_shape_was() {
        let cfg = config(IllusionShape::Globe, [0.5, 0.5, 1.0], 1.0);
        let mut src = IllusionSource::new(cfg.clone());
        let before = src.frame(4.0).unwrap();
        src.configure(&SourceKind::Illusion(IllusionConfig {
            spin_speed: 3.0,
            ..cfg.clone()
        }));
        assert_eq!(*src.frame(4.0).unwrap(), *before, "no jump");
        // A second on it has turned three radians more: as far as at spin one by seven seconds.
        let later = src.frame(5.0).unwrap();
        let mut steady = IllusionSource::new(cfg);
        assert_eq!(*later, *steady.frame(7.0).unwrap());
    }

    #[test]
    fn a_new_setting_or_viewpoint_is_a_new_picture() {
        let cfg = IllusionConfig {
            viewpoint: "seat".into(),
            ..config(IllusionShape::Globe, [0.5, 0.5, 1.0], 0.0)
        };
        let mut src = IllusionSource::new(cfg.clone());
        let plain = src.frame(0.0).unwrap();
        // The same settings again change nothing.
        src.configure(&SourceKind::Illusion(cfg.clone()));
        assert!(Arc::ptr_eq(&plain, &src.frame(0.0).unwrap()));
        src.configure(&SourceKind::Illusion(IllusionConfig { radius: 0.1, ..cfg }));
        let smaller = src.frame(0.0).unwrap();
        assert!(solid(&smaller).1 * 3 < solid(&plain).1);

        let mut project = lumap_core::project::demo_project();
        project.viewpoints = vec![viewpoint("seat", 0.05)];
        src.configure_project(&project);
        let seen = src.frame(0.0).unwrap();
        assert!(solid(&seen).0[2] < 384, "{:?}", solid(&seen).0);
        src.configure_project(&project);
        assert!(Arc::ptr_eq(&seen, &src.frame(0.0).unwrap()));
    }

    #[test]
    fn a_pixel_is_measured_where_the_viewer_sees_it() {
        assert_eq!(pixel_on_wall(None, Vec2::new(0.5, 0.5)), 1.0 / 432.0);
        // The view fills 0.4 of the picture's width: a pixel is 1 / 768 / 0.4 of the view
        // across, 16:9 of that in view heights.
        let h = viewpoint("seat", 0.05).homography().unwrap();
        let px = pixel_on_wall(Some(&h), Vec2::new(0.5, 0.5));
        assert!((px - 16.0 / 9.0 / 768.0 / 0.4).abs() < 1e-6, "{px}");
    }
}
