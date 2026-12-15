//! The rule on numbers, and on a drawn room: one flat wall with a picture frame, a door edge and
//! a skirting board, a projector 3 m away, and people made of ellipsoids. The room and its cases
//! are the ones of `docs/plans/people-and-cameras.md`.
use super::*;
use crate::framing;

fn said(shift: f64, share: f64) -> Side {
    Side {
        shift,
        share,
        grain: 2.0,
        seen: true,
    }
}

/// Sides that all agree, moved `dx` across and `dy` down.
fn slid(dx: f64, dy: f64) -> Sides {
    Sides {
        left: said(dx, 0.9),
        right: said(dx, 1.0),
        top: said(dy, 0.95),
        bottom: said(dy, 1.0),
    }
}

#[test]
fn a_move_needs_both_opposite_sides() {
    assert_eq!(answer(&slid(0.0, 1.0)), Answer::Still);
    let Answer::Moved { dx, dy } = answer(&slid(12.0, -4.0)) else {
        panic!("all four sides moved");
    };
    assert!((dx - 12.0).abs() < 1e-9 && (dy + 4.0).abs() < 1e-9);
    // Somebody at the left edge: it says another shift than the right one does.
    let s = Sides {
        left: said(24.0, 0.7),
        ..slid(0.0, 0.0)
    };
    assert_eq!(answer(&s), Answer::InTheWay);
    // Or its lines do not agree with each other, whatever the commonest says.
    let s = Sides {
        left: said(0.0, 0.3),
        ..slid(0.0, 0.0)
    };
    assert_eq!(answer(&s), Answer::InTheWay);
    let s = Sides {
        bottom: said(0.0, 0.2),
        ..slid(20.0, 0.0)
    };
    assert_eq!(answer(&s), Answer::InTheWay);
}

#[test]
fn a_side_off_the_picture_has_no_vote() {
    let off = Side::default();
    // Its partner is enough to say nothing moved...
    let s = Sides {
        right: off,
        ..slid(0.0, 0.0)
    };
    assert_eq!(answer(&s), Answer::Still);
    // ...and never enough to say it did.
    let s = Sides {
        right: off,
        ..slid(14.0, 0.0)
    };
    assert_eq!(answer(&s), Answer::CannotTell);
    let s = Sides {
        top: off,
        bottom: off,
        ..slid(14.0, 0.0)
    };
    assert_eq!(answer(&s), Answer::CannotTell);
    assert_eq!(answer(&Sides::default()), Answer::CannotTell);
}

#[test]
fn a_zoomed_picture_is_reshaped_and_not_slid() {
    let s = Sides {
        left: said(30.0, 0.95),
        right: said(-30.0, 0.95),
        top: said(17.0, 0.95),
        bottom: said(-17.0, 0.95),
    };
    assert_eq!(answer(&s), Answer::Reshaped);
    // Half of the lines is what a body leaves, not a lens.
    let s = Sides {
        left: said(30.0, 0.5),
        ..s
    };
    assert_eq!(answer(&s), Answer::InTheWay);
}

#[test]
fn a_shift_finer_than_a_camera_pixel_is_none() {
    let coarse = |shift| Side {
        shift,
        share: 1.0,
        grain: 16.0,
        seen: true,
    };
    let s = |shift| Sides {
        left: coarse(shift),
        right: coarse(shift),
        top: coarse(0.0),
        bottom: coarse(0.0),
    };
    assert_eq!(answer(&s(11.0)), Answer::Still);
    assert!(matches!(answer(&s(17.0)), Answer::Moved { .. }));
}

/// A rectangle of light in a 200 by 120 camera picture.
fn rect(r: [u32; 4]) -> Gray {
    Gray::from_fn(200, 120, |x, y| {
        let on = x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
        if on {
            255
        } else {
            0
        }
    })
}

/// A map of `proj` pixels read by `at` inside `r`, and nothing outside it.
fn map(r: [u32; 4], proj: (u32, u32), at: impl Fn(u32, u32) -> [f32; 2]) -> Correspondence {
    let mut read = vec![[f32::NAN; 2]; 200 * 120];
    for y in r[1]..r[3] {
        for x in r[0]..r[2] {
            read[(y * 200 + x) as usize] = at(x - r[0], y - r[1]);
        }
    }
    Correspondence {
        cam_w: 200,
        cam_h: 120,
        proj_w: proj.0,
        proj_h: proj.1,
        proj: read,
        confidence: vec![255; 200 * 120],
        band: Vec::new(),
    }
}

const LIT: [u32; 4] = [40, 20, 160, 100];

#[test]
fn shifts_are_told_in_the_projectors_own_pixels() {
    let then = rect(LIT);
    let upright = map(LIT, (240, 160), |x, y| [x as f32 * 2.0, y as f32 * 2.0]);
    // 5 camera pixels right and 3 up are 10 and 6 of the projector's.
    let s = sides(&then, &rect([45, 17, 165, 97]), &upright, (0.0, 0.0));
    let Answer::Moved { dx, dy } = answer(&s) else {
        panic!("{s:?}");
    };
    assert!((dx - 10.0).abs() < 0.5 && (dy + 6.0).abs() < 0.5, "{s:?}");
    // The camera moved as much: the projector did not.
    let s = sides(&then, &rect([45, 17, 165, 97]), &upright, (5.0, -3.0));
    assert_eq!(answer(&s), Answer::Still, "{s:?}");
    // A map with nothing in it: the projector's size tells what a pixel spans.
    let empty = map([0, 0, 0, 0], (240, 160), |_, _| [0.0; 2]);
    let s = sides(&then, &rect([45, 17, 165, 97]), &empty, (0.0, 0.0));
    let Answer::Moved { dx, .. } = answer(&s) else {
        panic!("{s:?}");
    };
    assert!((dx - 10.0).abs() < 0.5, "{s:?}");
}

#[test]
fn a_projector_on_its_side_is_read_the_right_way_round() {
    // Its columns run down the camera's picture, from the right to the left.
    let turned = map(LIT, (160, 240), |x, y| {
        [y as f32 * 2.0, (119 - x) as f32 * 2.0]
    });
    let s = sides(&rect(LIT), &rect([45, 20, 165, 100]), &turned, (0.0, 0.0));
    let Answer::Moved { dx, dy } = answer(&s) else {
        panic!("{s:?}");
    };
    assert!(dx.abs() < 0.5 && (dy + 10.0).abs() < 0.5, "{s:?}");
}

#[test]
fn light_that_runs_off_the_picture_is_not_asked_there() {
    let wide = [0, 20, 160, 100];
    let m = map(wide, (320, 160), |x, y| [x as f32 * 2.0, y as f32 * 2.0]);
    let s = sides(&rect(wide), &rect(wide), &m, (0.0, 0.0));
    assert!(!s.left.seen && s.right.seen, "{s:?}");
    assert_eq!(answer(&s), Answer::Still);
    let s = sides(&rect(wide), &rect([0, 20, 168, 100]), &m, (0.0, 0.0));
    assert_eq!(answer(&s), Answer::CannotTell, "{s:?}");
}

const W: u32 = 640;
const H: u32 = 360;
/// The projector: where it is, and how wide its picture is on the wall, in metres.
const PROJECTOR: V = [0.0, 1.3, 3.0];
const WIDE: f64 = 2.5;
const HIGH: f64 = WIDE * 9.0 / 16.0;

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(a: V) -> V {
    let l = dot(a, a).sqrt();
    [a[0] / l, a[1] / l, a[2] / l]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A part of somebody: an ellipsoid, and how much light it sends back.
struct Part {
    at: V,
    size: V,
    shade: f64,
}

fn person(x: f64, z: f64, tall: f64, cloth: f64) -> Vec<Part> {
    let k = tall / 1.75;
    let part = |y: f64, size: V, shade| Part {
        at: [x, y * k, z],
        size: size.map(|s| s * k),
        shade,
    };
    vec![
        part(1.62, [0.085, 0.12, 0.1], 0.45),
        part(1.18, [0.23, 0.33, 0.13], cloth),
        part(0.45, [0.17, 0.5, 0.11], 0.12),
    ]
}

fn cat(x: f64, y: f64, z: f64) -> Vec<Part> {
    vec![Part {
        at: [x, y, z],
        size: [0.2, 0.12, 0.08],
        shade: 0.1,
    }]
}

fn arm(x: f64, y: f64, z: f64) -> Vec<Part> {
    let part = |x, size| Part {
        at: [x, y, z],
        size,
        shade: 0.45,
    };
    vec![
        part(x, [0.35, 0.05, 0.05]),
        part(x + 0.4, [0.09, 0.06, 0.03]),
    ]
}

/// The nearest part the ray from `from` along `dir` meets, and how far away.
fn meets(from: V, dir: V, body: &[Part]) -> Option<(f64, &Part)> {
    let mut best: Option<(f64, &Part)> = None;
    for e in body {
        let p = sub(from, e.at);
        let p = [p[0] / e.size[0], p[1] / e.size[1], p[2] / e.size[2]];
        let v = [dir[0] / e.size[0], dir[1] / e.size[1], dir[2] / e.size[2]];
        let (a, b, c) = (dot(v, v), dot(p, v), dot(p, p) - 1.0);
        let q = b * b - a * c;
        if q < 0.0 {
            continue;
        }
        let t = (-b - q.sqrt()) / a;
        if t > 1e-4 && best.is_none_or(|(d, _)| t < d) {
            best = Some((t, e));
        }
    }
    best
}

/// How much light the wall sends back: paint, a dark picture frame, a door edge, skirting.
fn paint(x: f64, y: f64) -> f64 {
    let within = |a: f64, v: f64, b: f64| v > a && v < b;
    let frame = within(0.5, x, 0.95) && within(1.2, y, 1.75);
    let picture = within(0.54, x, 0.91) && within(1.24, y, 1.71);
    if frame && !picture {
        0.12
    } else if within(-0.79, x, -0.75) {
        0.35
    } else if y < 0.72 {
        0.5
    } else {
        0.72
    }
}

/// What one camera pixel looks at.
#[derive(Clone, Copy)]
struct Spot {
    shade: f64,
    /// How much of the projector's light it would get: none in somebody's shadow.
    light: f64,
    /// Where on the wall the projector's ray through it lands.
    lands: (f64, f64),
}

/// A camera looking at the middle of the picture, which fills 62 % of its width.
struct Camera {
    at: V,
    ahead: V,
    right: V,
    up: V,
    zoom: f64,
}

impl Camera {
    fn new(at: V) -> Self {
        let ahead = sub([0.0, 1.3, 0.0], at);
        let far = dot(ahead, ahead).sqrt();
        let ahead = unit(ahead);
        let right = unit(cross(ahead, [0.0, 1.0, 0.0]));
        Self {
            at,
            ahead,
            right,
            up: cross(right, ahead),
            zoom: f64::from(W) * 0.62 * far / WIDE,
        }
    }

    fn ray(&self, x: u32, y: u32) -> V {
        let across = (f64::from(x) - f64::from(W) / 2.0) / self.zoom;
        let down = (f64::from(y) - f64::from(H) / 2.0) / self.zoom;
        unit([0, 1, 2].map(|i| self.ahead[i] + across * self.right[i] - down * self.up[i]))
    }

    /// Where the ray through a pixel meets the wall, and how far away, with nobody there.
    fn wall(&self, dir: V) -> Option<(f64, V)> {
        (dir[2] < 0.0).then(|| {
            let t = -self.at[2] / dir[2];
            let p = [self.at[0] + dir[0] * t, self.at[1] + dir[1] * t, 0.0];
            (t, p)
        })
    }

    fn look(&self, body: &[Part]) -> Vec<Option<Spot>> {
        let mut seen = Vec::with_capacity((W * H) as usize);
        for y in 0..H {
            for x in 0..W {
                seen.push(self.spot(self.ray(x, y), body));
            }
        }
        seen
    }

    fn spot(&self, dir: V, body: &[Part]) -> Option<Spot> {
        let wall = self.wall(dir);
        let met = meets(self.at, dir, body).filter(|(t, _)| wall.is_none_or(|(w, _)| *t < w));
        let (point, faces, shade) = if let Some((t, e)) = met {
            let p = [0, 1, 2].map(|i| self.at[i] + dir[i] * t);
            let out = sub(p, e.at);
            let faces = unit([0, 1, 2].map(|i| out[i] / (e.size[i] * e.size[i])));
            (p, faces, e.shade)
        } else {
            let p = wall?.1;
            if p[1] < 0.0 {
                return None;
            }
            (p, [0.0, 0.0, 1.0], paint(p[0], p[1]))
        };
        let beam = sub(point, PROJECTOR);
        let far = dot(beam, beam).sqrt();
        let beam = unit(beam);
        let shaded = meets(PROJECTOR, beam, body).is_some_and(|(t, _)| t < far - 0.01);
        let reach = PROJECTOR[2] / (PROJECTOR[2] - point[2]);
        Some(Spot {
            shade,
            light: if shaded {
                0.0
            } else {
                (-dot(beam, faces)).max(0.0) * (PROJECTOR[2] / far).powi(2)
            },
            lands: (
                PROJECTOR[0] + (point[0] - PROJECTOR[0]) * reach,
                PROJECTOR[1] + (point[1] - PROJECTOR[1]) * reach,
            ),
        })
    }

    /// The scan's map: where each pixel the projector lit lands in its 1920 by 1080 picture.
    fn scan(&self, lit: &Gray) -> Correspondence {
        let mut proj = vec![[f32::NAN; 2]; (W * H) as usize];
        for y in 0..H {
            for x in 0..W {
                let Some((_, p)) = self.wall(self.ray(x, y)).filter(|_| lit.get(x, y) > 0) else {
                    continue;
                };
                let (u, v) = (
                    (p[0] / WIDE + 0.5) * 1920.0,
                    (0.5 - (p[1] - PROJECTOR[1]) / HIGH) * 1080.0,
                );
                if (0.0..1920.0).contains(&u) && (0.0..1080.0).contains(&v) {
                    proj[(y * W + x) as usize] = [u.floor() as f32 + 0.5, v.floor() as f32 + 0.5];
                }
            }
        }
        Correspondence {
            cam_w: W,
            cam_h: H,
            proj_w: 1920,
            proj_h: 1080,
            proj,
            confidence: vec![255; (W * H) as usize],
            band: Vec::new(),
        }
    }
}

/// The photo of what a camera sees with the projector at `level`, its picture moved `slide`
/// projector pixels to the right, in a room as bright as `room`.
fn photo(seen: &[Option<Spot>], level: f64, slide: f64, room: f64, noise: &mut u32) -> Gray {
    let slide = slide / 1920.0 * WIDE;
    let data = seen
        .iter()
        .map(|spot| {
            let Some(s) = spot else { return 10 };
            let on = (s.lands.0 - slide).abs() < WIDE / 2.0
                && (s.lands.1 - PROJECTOR[1]).abs() < HIGH / 2.0;
            let light = room + if on { level * s.light } else { 0.0 };
            let grey = (s.shade * light / 0.72 * 0.75).min(1.0).powf(1.0 / 2.2) * 255.0;
            *noise = noise.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let grain = f64::from(*noise >> 16) / 65_536.0 - 0.5;
            (grey + grain * 3.0).round().clamp(0.0, 255.0) as u8
        })
        .collect();
    Gray {
        width: W,
        height: H,
        data,
    }
}

/// Every case of the drawn room through one camera, with the room as bright as `room` at the
/// check: `(told right, something in the way)`. Panics on a wrong answer.
fn ask_the_room(camera: V, room: f64) -> (u32, u32) {
    let camera = Camera::new(camera);
    let mut noise = 7;
    let empty = camera.look(&[]);
    let then = framing::check(
        &photo(&empty, 1.0, 0.0, 0.06, &mut noise),
        &photo(&empty, 0.004, 0.0, 0.06, &mut noise),
    )
    .footprint;
    let map = camera.scan(&then);
    let bodies = [
        ("nobody", Vec::new()),
        ("an adult at the edge", person(-1.05, 0.5, 1.75, 0.04)),
        ("an adult a third in", person(-0.6, 0.6, 1.75, 0.1)),
        ("a child", person(-0.6, 0.6, 1.1, 0.2)),
        ("a cat", cat(-0.7, 1.0, 0.3)),
        ("an adult in the middle", person(0.0, 1.0, 1.75, 0.1)),
        ("somebody sitting", person(0.5, 1.5, 1.05, 0.1)),
        ("an arm", arm(-0.8, 1.5, 0.4)),
    ];
    let (mut right, mut way) = (0, 0);
    for (who, body) in &bodies {
        let seen = camera.look(body);
        // The projector moved by this many of its pixels: 0, 8 and 26 mm on the wall.
        for moved in [0.0, 6.0, 20.0] {
            let now = framing::check(
                &photo(&seen, 1.0, moved, room, &mut noise),
                &photo(&seen, 0.004, moved, room, &mut noise),
            )
            .footprint;
            let s = sides(&then, &now, &map, (0.0, 0.0));
            let says = answer(&s);
            // As near as one camera pixel can tell.
            let near = 3.0_f64.max(s.left.grain.max(s.right.grain));
            let good = match says {
                Answer::Still => moved == 0.0,
                Answer::Moved { dx, dy } => {
                    moved > 0.0 && (dx - moved).abs() <= near && dy.abs() <= 3.0
                }
                Answer::InTheWay | Answer::CannotTell => {
                    assert!(!body.is_empty(), "{who}, {moved} px: {says:?} {s:?}");
                    way += 1;
                    continue;
                }
                Answer::Reshaped => false,
            };
            assert!(good, "{who}, {moved} px: {says:?} {s:?}");
            right += 1;
        }
    }
    (right, way)
}

/// The numbers of the plan: people, a child and a cat never make a move, and a real move is
/// still seen past most of them.
#[test]
fn nobody_in_the_light_is_taken_for_a_moved_projector_from_beside_it() {
    let (right, way) = ask_the_room([0.35, 1.3, 3.0], 0.06);
    assert!(right >= 18 && right + way == 24, "{right} right, {way} way");
}

#[test]
fn nobody_in_the_light_is_taken_for_a_moved_projector_from_the_side() {
    let (right, way) = ask_the_room([2.0, 1.3, 2.4], 0.06);
    assert!(right >= 16 && right + way == 24, "{right} right, {way} way");
}
