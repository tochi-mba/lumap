//! How often the two-photo check is right, over many drawn rooms: "what moved" right 95 % of
//! the time, and no false alarm in 200 unmoved rooms under changed daylight.
//!
//! Every room is drawn from a fixed seed (no clock, no thread timing), so a run is the same on
//! every machine. The pictures are small (a 128 by 72 camera, a 256 by 144 projector: two
//! projector pixels to a camera pixel, as the bench test has) so that the suite stays quick in
//! a debug build. The projector and the camera stand a metre apart, so that a cabinet pulled
//! out from the wall moves its dots by several camera pixels, which is what the check can see
//! of an object.

use super::*;
use crate::testroom::{Pinhole, P3};

const CAM: (u32, u32) = (128, 72);
const PROJ: (u32, u32) = (256, 144);
/// The cabinet's face in most rooms, before it is moved: x and y extent, and how far it stands
/// off the wall.
const BOX_X: (f64, f64) = (-0.70, -0.15);
const BOX_Y: (f64, f64) = (0.70, 1.50);
const BOX_Z: f64 = 0.35;

/// A fixed-seed source of numbers (`SplitMix64`).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// A number in `lo..hi`.
    fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * ((self.next() >> 11) as f64 / (1u64 << 53) as f64)
    }
    /// -1 or 1.
    fn sign(&mut self) -> f64 {
        if self.next() & 1 == 0 {
            -1.0
        } else {
            1.0
        }
    }
}

/// One room: the paint on its wall (phases of its patterns) and where the cabinet's face is.
#[derive(Clone, Copy)]
struct Room {
    phase: [f64; 5],
    /// How strongly the wall and the cabinet are painted: 1, or less in a plain room.
    paint: f64,
    /// The camera's noise in this room's light, in grey levels either way.
    noise: f64,
    box_x: (f64, f64),
    box_y: (f64, f64),
    box_z: f64,
}

impl Room {
    fn new(dice: &mut Dice) -> Self {
        let mut phase = [0.0; 5];
        for p in &mut phase {
            *p = dice.between(0.0, std::f64::consts::TAU);
        }
        Self {
            phase,
            paint: 1.0,
            noise: 2.0,
            box_x: BOX_X,
            box_y: BOX_Y,
            box_z: BOX_Z,
        }
    }

    /// How much light the wall gives back at `(x, y)`, about 0.25 to 0.85.
    fn wall(&self, x: f64, y: f64) -> f64 {
        let ph = self.phase;
        let poster = if (x - 0.35).abs() < 0.22 && (y - 1.25).abs() < 0.30 {
            0.12
        } else {
            0.0
        };
        0.50 + 0.14 * (9.0 * x + ph[0]).sin() * (7.0 * y + ph[1]).cos()
            + 0.09 * (23.0 * x + ph[2]).sin() * (19.0 * y + ph[3]).sin()
            + poster
    }

    fn cabinet(&self, x: f64, y: f64) -> f64 {
        0.62 + 0.12 * (17.0 * x + self.phase[4]).sin() * (13.0 * y).cos()
    }

    /// Whether `(x, y)` at the cabinet's depth is on its face.
    fn on_box(&self, x: f64, y: f64) -> bool {
        (self.box_x.0..=self.box_x.1).contains(&x) && (self.box_y.0..=self.box_y.1).contains(&y)
    }

    /// The first thing a ray from `origin` along `dir` (towards the wall) meets, and how much
    /// light its paint gives back.
    fn hit(&self, origin: P3, dir: P3) -> Option<(P3, f64)> {
        if dir[2] >= -1e-9 {
            return None;
        }
        let tb = (self.box_z - origin[2]) / dir[2];
        if tb > 0.0 {
            let p = [origin[0] + dir[0] * tb, origin[1] + dir[1] * tb, self.box_z];
            if self.on_box(p[0], p[1]) {
                return Some((p, self.cabinet(p[0], p[1])));
            }
        }
        let t = -origin[2] / dir[2];
        let p = [origin[0] + dir[0] * t, origin[1] + dir[1] * t, 0.0];
        Some((p, self.wall(p[0], p[1])))
    }

    /// Whether the cabinet stands between the projector at `from` and the wall point `w`.
    fn shadowed(&self, from: P3, w: P3) -> bool {
        if w[2] >= self.box_z - 1e-9 {
            return false;
        }
        let s = (self.box_z - from[2]) / (w[2] - from[2]);
        let x = from[0] + (w[0] - from[0]) * s;
        let y = from[1] + (w[1] - from[1]) * s;
        (0.0..1.0).contains(&s) && self.on_box(x, y)
    }
}

/// What one camera pixel sees: how much light the place gives back, where it is across the
/// picture, and the projector pixel that lights it (`None`: no light of the projector there).
struct View {
    albedo: Vec<f64>,
    proj: Vec<Option<Vec2>>,
    /// The room's [`Room::noise`].
    noise: f64,
}

/// The ray through each camera pixel, as the bench test finds it: the pixel's place on a plane
/// a metre in front of the camera.
fn rays(cam: &Pinhole) -> impl Fn(u32, u32) -> P3 {
    let p0 = [cam.at[0], cam.at[1], cam.at[2] - 1.0];
    let b = cam.pixel(p0).unwrap_or(Vec2::ZERO);
    let ex = cam
        .pixel([p0[0] + 1e-3, p0[1], p0[2]])
        .unwrap_or(Vec2::ZERO)
        - b;
    let ey = cam
        .pixel([p0[0], p0[1] + 1e-3, p0[2]])
        .unwrap_or(Vec2::ZERO)
        - b;
    let det = ex.x * ey.y - ex.y * ey.x;
    move |cx, cy| {
        let d = Vec2::new(f64::from(cx) + 0.5, f64::from(cy) + 0.5) - b;
        [
            (d.x * ey.y - d.y * ey.x) / det * 1e-3,
            (ex.x * d.y - ex.y * d.x) / det * 1e-3,
            -1.0,
        ]
    }
}

fn view(room: &Room, proj: &Pinhole, cam: &Pinhole) -> View {
    let ray = rays(cam);
    let (cw, ch) = cam.size;
    let n = (cw * ch) as usize;
    let (mut albedo, mut lit) = (vec![0.0; n], vec![None; n]);
    for cy in 0..ch {
        for cx in 0..cw {
            let i = (cy * cw + cx) as usize;
            let Some((w, a)) = room.hit(cam.at, ray(cx, cy)) else {
                continue;
            };
            albedo[i] = 0.5 + (a - 0.5) * room.paint;
            lit[i] = proj
                .pixel(w)
                .filter(|p| {
                    p.x >= 0.0
                        && p.y >= 0.0
                        && p.x < f64::from(proj.size.0)
                        && p.y < f64::from(proj.size.1)
                })
                .filter(|_| !room.shadowed(proj.at, w));
        }
    }
    View {
        albedo,
        proj: lit,
        noise: room.noise,
    }
}

/// The scan's map of a view.
fn map_of(v: &View) -> Correspondence {
    Correspondence {
        cam_w: CAM.0,
        cam_h: CAM.1,
        proj_w: PROJ.0,
        proj_h: PROJ.1,
        proj: v
            .proj
            .iter()
            .map(|p| p.map_or([f32::NAN; 2], |p| [p.x as f32, p.y as f32]))
            .collect(),
        confidence: vec![240; v.proj.len()],
        band: Vec::new(),
    }
}

/// The room's own light: `amb` times the lamp the scan had, and daylight from a window on the
/// right that adds up to `window` grey levels across the picture.
#[derive(Clone, Copy)]
struct Daylight {
    amb: f64,
    window: f64,
}

/// A photo of `v` with the projector showing `pat` (`None`: dark), under `day`, with a little
/// sensor noise drawn from `seed`.
fn photo(v: &View, pat: Option<&Gray>, day: Daylight, seed: u64) -> Gray {
    let (cw, ch) = CAM;
    Gray::from_fn(cw, ch, |x, y| {
        let i = (y * cw + x) as usize;
        let a = v.albedo[i];
        let room = (35.0 * day.amb + day.window * f64::from(x) / f64::from(cw)) * a;
        let light = v.proj[i].map_or(0.0, |p| pat.map_or(0.0, |g| g.sample(p.x, p.y)) * 0.72 * a);
        let mut d = Dice(seed ^ (u64::from(x) << 32) ^ u64::from(y).wrapping_mul(0x51_7CC1));
        let noise = d.between(-v.noise, v.noise);
        (room + light + noise).clamp(0.0, 255.0) as u8
    })
}

/// The rig as scanned: the projector and the camera a metre apart, both on the wall's middle.
fn rig() -> (Pinhole, Pinhole) {
    (
        Pinhole::new([-0.5, 1.2, 2.8], [0.0, 1.2, 0.0], 2.4, PROJ, 0.0),
        Pinhole::new([0.5, 1.3, 2.9], [0.0, 1.2, 0.0], 3.0, CAM, 0.0),
    )
}

/// A scanned room: its map, its white and black photos, and the guard spots kept with it (the
/// cabinet's face named, as a mapped surface on it would be).
struct Scanned {
    room: Room,
    corr: Correspondence,
    white: Gray,
    black: Gray,
    spots: Vec<GuardSpot>,
    plus: Gray,
    minus: Gray,
}

fn scan(room: Room, seed: u64) -> Scanned {
    let (proj, cam) = rig();
    let v = view(&room, &proj, &cam);
    let lamp = Daylight {
        amb: 1.0,
        window: 0.0,
    };
    let full = Gray::from_fn(PROJ.0, PROJ.1, |_, _| 255);
    let (white, black) = (
        photo(&v, Some(&full), lamp, seed),
        photo(&v, None, lamp, seed ^ 1),
    );
    let corr = map_of(&v);
    let face: Vec<[f64; 2]> = [
        [room.box_x.0, room.box_y.1],
        [room.box_x.1, room.box_y.1],
        [room.box_x.1, room.box_y.0],
        [room.box_x.0, room.box_y.0],
    ]
    .iter()
    .filter_map(|&[x, y]| proj.pixel([x, y, BOX_Z]).map(|p| [p.x, p.y]))
    .collect();
    let spots = select_guard_spots(&corr, &white, &black, &[("cabinet", &face)], 24);
    let (plus, minus) = dot_patterns(PROJ.0, PROJ.1, &spots, &DotPatternConfig::default());
    Scanned {
        room,
        corr,
        white,
        black,
        spots,
        plus,
        minus,
    }
}

/// The two dot photos taken of `s` with the projector at `proj`, the camera at `cam` and the
/// cabinet's face `box_z` off the wall, under `day`.
fn check(
    s: &Scanned,
    proj: &Pinhole,
    cam: &Pinhole,
    box_z: f64,
    day: Daylight,
    seed: u64,
) -> RealignVerdict {
    let room = Room { box_z, ..s.room };
    let v = view(&room, proj, cam);
    realign_from_dot_photos(
        &s.white,
        &s.black,
        &s.corr,
        &s.spots,
        &photo(&v, Some(&s.plus), day, seed ^ 2),
        &photo(&v, Some(&s.minus), day, seed ^ 3),
        &RealignSettings::default(),
    )
}

/// What really moved in one trial.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Truth {
    Nothing,
    Camera,
    Projector,
    Cabinet,
}

/// Whether the check named what really moved.
fn named(truth: Truth, verdict: &RealignVerdict) -> bool {
    match (truth, verdict) {
        (Truth::Nothing, RealignVerdict::Unchanged(_)) => true,
        (Truth::Camera, RealignVerdict::Repaired(r)) => r.subject == MovedSubject::Camera,
        (Truth::Projector, RealignVerdict::Repaired(r)) => r.subject == MovedSubject::Projector,
        (Truth::Cabinet, RealignVerdict::ObjectMoved(r)) => {
            r.subject
                == MovedSubject::Object {
                    faces: vec!["cabinet".into()],
                }
        }
        _ => false,
    }
}

/// A place `d` metres from `to`, in a random direction across the wall.
fn aside(dice: &mut Dice, to: P3, d: f64) -> P3 {
    let angle = dice.between(0.0, std::f64::consts::TAU);
    [to[0] + d * angle.cos(), to[1] + d * angle.sin(), to[2]]
}

/// One trial of `truth` in a room drawn from `dice`: the move is as big as a knock gives
/// (the projector turned 0.6 to 1 degree, zoomed 1 to 2 %, pushed up to 1 cm; the camera
/// turned 0.8 to 1.5 degrees; the cabinet pulled 30 to 45 cm out from the wall), and the
/// daylight has changed since the scan.
fn trial(truth: Truth, dice: &mut Dice) -> (bool, RealignVerdict) {
    let seed = dice.next();
    let s = scan(Room::new(dice), seed);
    let (proj, cam) = rig();
    let day = Daylight {
        amb: dice.between(0.6, 1.5),
        window: dice.between(0.0, 20.0),
    };
    let (mut p, mut c, mut box_z) = (proj, cam, BOX_Z);
    let aim = [0.0, 1.2, 0.0];
    match truth {
        Truth::Nothing => {}
        Truth::Camera => {
            let turn = dice.between(0.8, 1.5).to_radians().tan() * 2.94;
            c = Pinhole::new(cam.at, aside(dice, [0.0, 1.2, 0.0], turn), 3.0, CAM, 0.0);
        }
        Truth::Projector => {
            let turn = dice.between(0.6, 1.0).to_radians().tan() * 2.84;
            let zoom = 1.0 + dice.sign() * dice.between(0.01, 0.02);
            let push = dice.between(0.0, 0.01);
            let at = [proj.at[0] + push, proj.at[1], proj.at[2]];
            p = Pinhole::new(at, aside(dice, aim, turn), 2.4 * zoom, PROJ, 0.0);
        }
        Truth::Cabinet => box_z = BOX_Z + dice.between(0.30, 0.45),
    }
    let verdict = check(&s, &p, &c, box_z, day, seed);
    (named(truth, &verdict), verdict)
}

/// Runs `n` trials, each kind in turn, from `seed`; returns how many named what moved, and
/// the ones that did not, for the message.
fn trials(seed: u64, n: usize) -> (usize, Vec<String>) {
    let kinds = [
        Truth::Nothing,
        Truth::Camera,
        Truth::Projector,
        Truth::Cabinet,
    ];
    let mut dice = Dice(seed);
    let (mut right, mut wrong) = (0, Vec::new());
    for i in 0..n {
        let truth = kinds[i % kinds.len()];
        let (ok, verdict) = trial(truth, &mut dice);
        if ok {
            right += 1;
        } else {
            wrong.push(format!("trial {i} ({truth:?}): {verdict:?}"));
        }
    }
    (right, wrong)
}

// Each of the two runs is 20 rooms, five of each kind; 19 of 20 named right is 95 %.
// Expected time in a debug build: about five renders of 9 216 pixels and one solve per room,
// some 3 to 6 seconds per run.

#[test]
fn what_moved_is_named_right_in_95_percent_of_rooms_first_twenty() {
    let (right, wrong) = trials(0x0B0E_D001, 20);
    assert!(right >= 19, "{right} of 20 right: {wrong:#?}");
}

#[test]
fn what_moved_is_named_right_in_95_percent_of_rooms_second_twenty() {
    let (right, wrong) = trials(0x0B0E_D002, 20);
    assert!(right >= 19, "{right} of 20 right: {wrong:#?}");
}

/// Second run, trial 19 (seed `0x0B0E_D002`, index 19, `Truth::Cabinet`): previously took a
/// wrong ~7 px camera move and offered a ~11.7 px projector repair. A pulled cabinet must
/// never produce a repair.
#[test]
fn second_run_trial_19_never_offers_a_projector_repair() {
    let kinds = [
        Truth::Nothing,
        Truth::Camera,
        Truth::Projector,
        Truth::Cabinet,
    ];
    let mut dice = Dice(0x0B0E_D002);
    let mut verdict = None;
    for i in 0..=19 {
        let (_, v) = trial(kinds[i % kinds.len()], &mut dice);
        if i == 19 {
            verdict = Some(v);
        }
    }
    let v = verdict.unwrap();
    assert!(
        !matches!(v, RealignVerdict::Repaired(_)),
        "second run trial 19 offered a repair: {v:?}"
    );
}

/// Neither the projector nor the camera moved in any of these rooms, only the cabinet, by 5 to
/// 30 cm: too little to spoil the whole picture's correlation (0.79 to 0.94 in most), so the
/// camera's measure followed the cabinet by 1 to 7 camera pixels and was believed, and the
/// "projector" was then put back by as much. Half the rooms have the cabinet mapped, half have
/// no surface on it.
#[test]
fn a_cabinet_moved_by_a_little_never_moves_the_picture() {
    let mut dice = Dice(0x0B0E_D003);
    let (proj, cam) = rig();
    let mut wrong = Vec::new();
    for i in 0..16 {
        let seed = dice.next();
        let mut s = scan(Room::new(&mut dice), seed);
        if i % 2 == 1 {
            for spot in &mut s.spots {
                spot.face_id = None;
            }
        }
        let by = dice.sign() * dice.between(0.05, 0.30);
        let day = Daylight {
            amb: dice.between(0.6, 1.5),
            window: dice.between(0.0, 20.0),
        };
        let verdict = check(&s, &proj, &cam, BOX_Z + by, day, seed);
        let moves_the_projector = match &verdict {
            RealignVerdict::Repaired(_) => true,
            RealignVerdict::ObjectMoved(r) => r.projector_shift_px > 0.0,
            RealignVerdict::Unchanged(_) | RealignVerdict::ScanAgain { .. } => false,
        };
        if moves_the_projector {
            wrong.push(format!("room {i}, cabinet moved {by:.2} m: {verdict:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Two cabinets nobody mapped, pulled out so that the camera's measure comes out under a camera
/// pixel (0.8, and none at all) with a correlation of 0.67 and 0.53: it looks like a still
/// camera, and the "projector" was then put back by 8.6 and 15.9 projector pixels (in a port of
/// this bench, 2026-12-22). The room's tiles say otherwise.
#[test]
fn a_pulled_cabinet_that_leaves_the_camera_looking_still_never_moves_the_picture() {
    let (proj, cam) = rig();
    for (state, box_x, box_y, by) in [
        (0xE162_C272_4DA9_803F, BOX_X, BOX_Y, 0.301),
        (
            0xB54C_DA59_3010_6184,
            (-0.524, 1.069),
            (0.628, 1.640),
            0.218,
        ),
    ] {
        let mut dice = Dice(state);
        let seed = dice.next();
        let room = Room {
            box_x,
            box_y,
            ..Room::new(&mut dice)
        };
        let mut s = scan(room, seed);
        for spot in &mut s.spots {
            spot.face_id = None;
        }
        let day = Daylight {
            amb: dice.between(0.6, 1.5),
            window: dice.between(0.0, 20.0),
        };
        let verdict = check(&s, &proj, &cam, BOX_Z + by, day, seed);
        assert!(
            matches!(verdict, RealignVerdict::ScanAgain { .. }),
            "cabinet pulled {by} m: {verdict:?}"
        );
    }
}

/// A plain room (a third of the paint) under little light (more than twice the noise) scores
/// under 0.75 although nothing in it moved. A projector bumped there is still put back in these
/// rooms, where the camera's measure stays under a camera pixel; noise that takes it over one is
/// refused, as before the room was asked.
#[test]
fn a_projector_bumped_in_a_dim_plain_room_is_put_back() {
    let (proj, cam) = rig();
    for state in [
        0x0D1A_0009,
        0x0D1A_000C,
        0x0D1A_000F,
        0x0D1A_0013,
        0x0D1A_0015,
    ] {
        let mut dice = Dice(state);
        let seed = dice.next();
        let room = Room {
            paint: 0.3,
            noise: 5.2,
            ..Room::new(&mut dice)
        };
        let s = scan(room, seed);
        let day = Daylight {
            amb: dice.between(0.6, 1.5),
            window: dice.between(0.0, 20.0),
        };
        let turn = dice.between(0.6, 1.0).to_radians().tan() * 2.84;
        let aim = aside(&mut dice, [0.0, 1.2, 0.0], turn);
        let bumped = Pinhole::new(proj.at, aim, 2.4, PROJ, 0.0);
        let verdict = check(&s, &bumped, &cam, BOX_Z, day, seed);
        let RealignVerdict::Repaired(r) = &verdict else {
            panic!("room {state:#x}: expected a repair, got {verdict:?}");
        };
        assert_eq!(r.subject, MovedSubject::Projector, "room {state:#x}");
        assert!(r.camera_score < 0.75, "not a dim room: {}", r.camera_score);
        // The repair is the bump: places on the wall are lit by the pixels it says.
        for place in [[-0.9, 0.7, 0.0], [0.9, 0.7, 0.0], [0.0, 1.7, 0.0]] {
            let was = proj.pixel(place).unwrap();
            let off = r.projector_move.map(was).unwrap();
            let off = off.distance(bumped.pixel(place).unwrap());
            assert!(off < 1.5, "room {state:#x}: {off:.2} projector pixels off");
        }
    }
}

/// `rooms` unmoved rooms from `seed`, each checked under `days` different daylights (lamp
/// dimmer or brighter, a window letting in light from one side); returns every check that did
/// not say *unchanged*.
fn false_alarms(seed: u64, rooms: usize, days: usize) -> Vec<String> {
    let mut dice = Dice(seed);
    let (proj, cam) = rig();
    let mut alarms = Vec::new();
    for r in 0..rooms {
        let room_seed = dice.next();
        let s = scan(Room::new(&mut dice), room_seed);
        let v = view(&s.room, &proj, &cam);
        for d in 0..days {
            let day = Daylight {
                amb: dice.between(0.5, 1.6),
                window: dice.between(0.0, 25.0),
            };
            let seed = dice.next();
            let verdict = realign_from_dot_photos(
                &s.white,
                &s.black,
                &s.corr,
                &s.spots,
                &photo(&v, Some(&s.plus), day, seed),
                &photo(&v, Some(&s.minus), day, seed ^ 7),
                &RealignSettings::default(),
            );
            if !matches!(verdict, RealignVerdict::Unchanged(_)) {
                alarms.push(format!("room {r}, daylight {d}: {verdict:?}"));
            }
        }
    }
    alarms
}

// 200 unmoved checks in four runs of 50 (five rooms, ten daylights each), so that they run side
// by side. Each check is two photos composed from a view worked out once per room, and one
// solve: expected 3 to 6 seconds per run in a debug build.

#[test]
fn no_false_alarm_in_unmoved_rooms_with_changed_daylight_part_1() {
    let alarms = false_alarms(0xDA71_0001, 5, 10);
    assert!(alarms.is_empty(), "{alarms:#?}");
}

#[test]
fn no_false_alarm_in_unmoved_rooms_with_changed_daylight_part_2() {
    let alarms = false_alarms(0xDA71_0002, 5, 10);
    assert!(alarms.is_empty(), "{alarms:#?}");
}

#[test]
fn no_false_alarm_in_unmoved_rooms_with_changed_daylight_part_3() {
    let alarms = false_alarms(0xDA71_0003, 5, 10);
    assert!(alarms.is_empty(), "{alarms:#?}");
}

#[test]
fn no_false_alarm_in_unmoved_rooms_with_changed_daylight_part_4() {
    let alarms = false_alarms(0xDA71_0004, 5, 10);
    assert!(alarms.is_empty(), "{alarms:#?}");
}
