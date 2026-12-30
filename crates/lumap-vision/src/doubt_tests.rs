#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]
use super::*;
use crate::closeup::Shot;
use crate::graycode::Axis;

/// The camera: 160 by 96, seeing projector pixel `(4 x + 2, 4 y + 2)` at its pixel `(x, y)`
/// of a 640 by 384 projector, where nothing else is said.
const CW: u32 = 160;
const CH: u32 = 96;
const SIZE: (u32, u32) = (640, 384);

/// What a camera pixel saw.
#[derive(Clone, Copy)]
struct Px {
    /// Read at all.
    read: bool,
    /// Finest stripe pairs it missed.
    band: u8,
    /// How far right of the wall what it sees is lit, projector pixels.
    shift: f32,
    white: u8,
    black: u8,
}

const WALL: Px = Px {
    read: true,
    band: 0,
    shift: 0.0,
    white: 150,
    black: 10,
};

struct Room {
    corr: Correspondence,
    map: ProjectorMap,
    white: Gray,
    black: Gray,
    steps: Steps,
}

fn room(at: impl Fn(u32, u32) -> Px) -> Room {
    let n = (CW * CH) as usize;
    let mut corr = Correspondence {
        cam_w: CW,
        cam_h: CH,
        proj_w: SIZE.0,
        proj_h: SIZE.1,
        proj: vec![[f32::NAN; 2]; n],
        confidence: vec![0; n],
        band: Vec::new(),
    };
    for y in 0..CH {
        for x in 0..CW {
            let p = at(x, y);
            let i = (y * CW + x) as usize;
            if p.read {
                corr.proj[i] = [(4 * x + 2) as f32 + p.shift, (4 * y + 2) as f32];
                corr.confidence[i] = p.white - p.black;
                corr.set_band(i, p.band);
            }
        }
    }
    let white = Gray::from_fn(CW, CH, |x, y| at(x, y).white);
    let black = Gray::from_fn(CW, CH, |x, y| at(x, y).black);
    let map = corr.invert();
    let steps = crate::depth::steps(&corr);
    Room {
        corr,
        map,
        white,
        black,
        steps,
    }
}

impl Room {
    fn input<'a>(&'a self, surfaces: &'a [(String, Vec<Vec2>)]) -> Input<'a> {
        Input {
            corr: &self.corr,
            map: &self.map,
            white: &self.white,
            black: &self.black,
            white_gain: 1.0,
            black_gain: 1.0,
            glow: None,
            errors: None,
            steps: Some(&self.steps),
            surfaces,
        }
    }
}

fn inside(x: u32, y: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
    (x0..x1).contains(&x) && (y0..y1).contains(&y)
}

/// A room with one of everything a scan can be unsure of, each in its own place (camera
/// pixels): a glossy white box that clips, a dark corner, a patch read only coarsely, a hole,
/// and something standing in front of the wall.
fn troubled() -> Room {
    room(|x, y| {
        let mut p = WALL;
        if inside(x, y, 10, 10, 30, 30) {
            (p.white, p.black) = (255, 30);
        }
        if inside(x, y, 120, 10, 150, 30) {
            (p.white, p.black) = (14, 6);
        }
        if inside(x, y, 120, 60, 150, 90) {
            p.band = 4;
        }
        if inside(x, y, 20, 60, 40, 85) {
            p.read = false;
        }
        if inside(x, y, 75, 40, 95, 65) {
            p.shift = 40.0;
        }
        p
    })
}

/// A rectangle, projector pixels.
fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Vec2> {
    vec![
        Vec2::new(x0, y0),
        Vec2::new(x1, y0),
        Vec2::new(x1, y1),
        Vec2::new(x0, y1),
    ]
}

fn job_at(jobs: &[Job], px: u32, py: u32) -> Option<&Job> {
    jobs.iter().find(|j| {
        let [x, y, w, h] = j.area;
        inside(px, py, x, y, x + w, y + h)
    })
}

#[test]
fn a_clean_scan_has_nothing_to_doubt() {
    let clean = room(|_, _| WALL);
    let surfaces = vec![("wall".to_string(), rect(100.0, 100.0, 300.0, 300.0))];
    let input = clean.input(&surfaces);
    let tiles = input.tiles();
    assert_eq!((tiles.cols, tiles.rows), (10, 6));
    for r in 0..tiles.rows {
        for c in 0..tiles.cols {
            let t = tiles.at(c, r).expect("every tile is seen");
            assert!(t.doubt() < DOUBTFUL, "({c}, {r}): {t:?}");
            assert_eq!((t.white, t.black), (150, 10));
        }
    }
    let plan = plan(&input, &Limits::default());
    assert!(plan.jobs.is_empty(), "{:?}", plan.jobs);
    assert_eq!(plan.doubtful, 0);
    assert_eq!(plan.surfaces, [("wall".to_string(), 0.0)]);
}

#[test]
fn every_kind_of_doubt_is_found_where_it_is() {
    let room = troubled();
    let input = room.input(&[]);
    let tiles = input.tiles();
    // The glossy box (camera 10..30 is projector 42..122): the tile at 64..128 is mostly it.
    let glare = tiles.at(1, 1).unwrap();
    assert!(glare.shares.glare > 0.6, "{glare:?}");
    assert_eq!(tiles.doubtful(1, 1), Some(Reason::Glare));
    // The dark corner, the coarse patch and the hole.
    assert_eq!(tiles.doubtful(8, 1), Some(Reason::Dark));
    assert_eq!(tiles.doubtful(8, 4), Some(Reason::Coarse));
    let hole = tiles.at(2, 4).unwrap();
    assert!(hole.shares.unread > 0.3, "{hole:?}");
    assert_eq!(tiles.doubtful(2, 4), Some(Reason::Unread));
    // Beside the thing in front of the wall, the wall behind it is in its shadow: never read,
    // and the map steps.
    let side = tiles.at(4, 3).unwrap();
    assert!(side.doubt() >= DOUBTFUL, "{side:?}");
    assert!(
        side.shares.unread > 0.0 || side.shares.edge > 0.0,
        "{side:?}"
    );
    // Plain wall is not doubted.
    assert_eq!(tiles.doubtful(2, 0), None);
    assert_eq!(tiles.doubtful(0, 5), None);

    let jobs = candidates(&input);
    let glare = job_at(&jobs, 80, 80).expect("a job on the glossy box");
    assert_eq!(glare.reason, Reason::Glare);
    assert!(
        glare.settings.level <= 110 && glare.settings.surround == 0,
        "{glare:?}"
    );
    let dark = job_at(&jobs, 540, 80).expect("a job on the dark corner");
    assert_eq!(dark.reason, Reason::Dark);
    assert_eq!(dark.settings.level, 255);
    let coarse = job_at(&jobs, 540, 300).expect("a job on the coarse patch");
    assert_eq!(coarse.reason, Reason::Coarse);
    let hole = job_at(&jobs, 120, 290).expect("a job on the hole");
    assert_eq!(hole.reason, Reason::Unread);
    assert!(
        job_at(&jobs, 270, 200).is_some(),
        "a job beside the thing in front"
    );
    assert!(job_at(&jobs, 360, 30).is_none(), "none on plain wall");
    // Boxes are padded tiles, inside the picture.
    for j in &jobs {
        let [x, y, w, h] = j.area;
        assert!(x + w <= SIZE.0 && y + h <= SIZE.1, "{j:?}");
        assert!(w >= TILE && h >= TILE, "{j:?}");
        assert!(j.seconds > 0.0);
    }
    // Ranked most worth first.
    assert!(jobs.windows(2).all(|w| w[0].rank >= w[1].rank));
}

#[test]
fn surfaces_name_their_jobs_and_say_how_much_of_their_outline_is_in_doubt() {
    let room = troubled();
    let surfaces = vec![
        ("white box".to_string(), rect(40.0, 40.0, 124.0, 124.0)),
        ("poster".to_string(), rect(10.0, 330.0, 50.0, 380.0)),
    ];
    let input = room.input(&surfaces);
    let plan = plan(&input, &Limits::default());
    let share = |id: &str| plan.surfaces.iter().find(|s| s.0 == id).unwrap().1;
    assert!(share("white box") > 0.5, "{:?}", plan.surfaces);
    assert_eq!(share("poster"), 0.0);
    let glare = job_at(&plan.jobs, 80, 80).unwrap();
    assert_eq!(glare.surfaces, ["white box"]);
    // Asked for by hand, a box over the white box is read for glare, and says whose it is.
    let by_hand = job_for(&input, [40, 40, 84, 84]).unwrap();
    assert_eq!(by_hand.reason, Reason::Glare);
    assert_eq!(by_hand.surfaces, ["white box"]);
    assert!(by_hand.settings.level <= 110);
    // A box on plain wall is read as coarse: finer and lit for it.
    let wall = job_for(&input, [330, 10, 50, 40]).unwrap();
    assert_eq!(wall.reason, Reason::Coarse);
    assert!(
        job_for(&input, [700, 10, 50, 40]).is_none(),
        "off the picture"
    );
}

/// A job of a given rank and length.
fn job(rank: f64, seconds: f64) -> Job {
    Job {
        area: [0, 0, 64, 64],
        reason: Reason::Coarse,
        settings: choose(Reason::Coarse, &stats(Shares::default(), 150, 10)),
        surfaces: Vec::new(),
        rank,
        seconds,
    }
}

#[test]
fn the_jobs_worth_most_are_kept_within_the_number_and_the_time() {
    let jobs = vec![job(1.0, 50.0), job(3.0, 100.0), job(2.0, 200.0)];
    // In time order of worth, a job too long for the time left is passed over for a shorter.
    let (kept, left) = limit(
        jobs.clone(),
        |j| j,
        &Limits {
            jobs: 6,
            seconds: 160.0,
        },
    );
    assert_eq!(kept.iter().map(|j| j.rank).collect::<Vec<_>>(), [3.0, 1.0]);
    assert_eq!(left, 1);
    let (kept, left) = limit(
        jobs.clone(),
        |j| j,
        &Limits {
            jobs: 2,
            seconds: 1000.0,
        },
    );
    assert_eq!(kept.iter().map(|j| j.rank).collect::<Vec<_>>(), [3.0, 2.0]);
    assert_eq!(left, 1);
    let (kept, left) = limit(
        jobs,
        |j| j,
        &Limits {
            jobs: 6,
            seconds: 10.0,
        },
    );
    assert!(kept.is_empty());
    assert_eq!(left, 3);
    // The default: six jobs, four minutes.
    assert_eq!(
        Limits::default(),
        Limits {
            jobs: 6,
            seconds: 240.0
        }
    );
    // A whole troubled room fits the default.
    let room = troubled();
    let plan = plan(&room.input(&[]), &Limits::default());
    assert!(!plan.jobs.is_empty());
    assert!(plan.jobs.len() <= 6);
    assert!(plan.jobs.iter().map(|j| j.seconds).sum::<f64>() <= 240.0);
    assert!(plan.doubtful >= plan.jobs.len());
}

fn stats(shares: Shares, white: u8, black: u8) -> Stats {
    Stats {
        shares,
        white,
        bright: white,
        black,
        seen: 100,
    }
}

#[test]
fn glare_dims_the_stripes_darkness_brightens_them_and_edges_get_finer_ones() {
    // A thing that clips under white: 110, or 80 when most of it does, on black.
    let clipped = |share: f64| {
        let s = Shares {
            glare: share,
            ..Shares::default()
        };
        choose(Reason::Glare, &stats(s, 255, 30))
    };
    assert_eq!(clipped(0.5).level, 110);
    assert_eq!(clipped(0.9).level, 80);
    assert_eq!(clipped(0.5).surround, 0);
    // A glossy thing short of clipping: brought down to read about 160, never over.
    let gloss = choose(Reason::Glare, &stats(Shares::default(), 240, 20));
    assert_eq!(gloss.level, 160);
    let paler = choose(Reason::Glare, &stats(Shares::default(), 248, 40));
    assert!(paler.level < 160, "{paler:?}");
    // Dark: all the light there is, and steadier photos.
    let dark = choose(Reason::Dark, &stats(Shares::default(), 14, 6));
    assert_eq!((dark.level, dark.low), (255, 0));
    assert!(dark.frames >= 5 && dark.surround == DIM);
    // Washed out: all the light, seven frames after a long settle, a floor of 3 levels.
    let washed = choose(Reason::Washed, &stats(Shares::default(), 190, 175));
    assert_eq!(
        (washed.level, washed.frames, washed.min_diff),
        (255, 7, crate::closeup::SLOW_MIN_DIFF)
    );
    assert!(washed.settle_ms > 1500);
    // Unread or coarse: lit for the place, a lower floor than the room scan's.
    let lit = choose(Reason::Coarse, &stats(Shares::default(), 230, 10));
    assert_eq!(lit.level, 220);
    assert!(lit.min_diff < crate::closeup::MIN_DIFF);
    let uneven = choose(Reason::Uneven, &stats(Shares::default(), 150, 10));
    assert!(uneven.frames > lit.frames, "noisy readings get more frames");
    // Edges get a bit finer, unless the place is too faint for fine stripes.
    let edge = choose(Reason::Edge, &stats(Shares::default(), 150, 10));
    assert_eq!(edge.finest, crate::closeup::FINEST - 1);
    let along = Shares {
        edge: 0.3,
        ..Shares::default()
    };
    assert_eq!(
        choose(Reason::Coarse, &stats(along, 150, 10)).finest,
        crate::closeup::FINEST - 1
    );
    assert_eq!(
        choose(Reason::Washed, &stats(along, 190, 175)).finest,
        crate::closeup::FINEST
    );
    assert_eq!(lit.finest, crate::closeup::FINEST);
    // The main reason is the heaviest; nothing at all is no reason.
    assert_eq!(Shares::default().main(), None);
    let mixed = Shares {
        coarse: 0.9,
        glare: 0.5,
        ..Shares::default()
    };
    assert_eq!(mixed.main(), Some(Reason::Coarse));
    assert!((mixed.doubt() - (0.9 * 0.6 + 0.5)).abs() < 1e-9);
    for r in Reason::ALL {
        assert!(!r.code().is_empty() && !r.say().is_empty());
    }
    let plane_unsure = choose(
        Reason::PlaneNotSure,
        &stats(
            Shares {
                plane_not_sure: 1.0,
                ..Shares::default()
            },
            150,
            10,
        ),
    );
    assert_eq!(plane_unsure.finest, crate::closeup::FINEST - 1);
    assert!(plane_unsure.frames >= 5 && plane_unsure.surround == DIM);
    assert_eq!(Reason::PlaneNotSure.code(), "plane_not_sure");
    assert_eq!(Reason::PlaneNotSure.say(), "plane not sure");
}

#[test]
fn a_job_shows_stripes_only_in_its_box_at_its_level_on_its_surround() {
    let glare = Job {
        area: [100, 50, 128, 96],
        reason: Reason::Glare,
        settings: choose(
            Reason::Glare,
            &stats(
                Shares {
                    glare: 0.5,
                    ..Shares::default()
                },
                255,
                30,
            ),
        ),
        surfaces: Vec::new(),
        rank: 1.0,
        seconds: 1.0,
    };
    let scan = glare.scan(SIZE).unwrap();
    assert_eq!((scan.level, scan.low, scan.surround), (110, 13, 0));
    assert_eq!(scan.min_diff, glare.settings.min_diff);
    let shots = scan.shots();
    assert!(scan.render(Shot::Grey).data.iter().all(|v| *v == 0));
    for shot in &shots[1..] {
        let picture = scan.render(*shot);
        for (x, y) in [(99, 60), (228, 60), (150, 49), (150, 146), (0, 0)] {
            assert_eq!(picture.get(x, y), 0, "{shot:?} at ({x}, {y})");
        }
        for (x, y) in [(100, 50), (227, 145), (160, 100)] {
            let v = picture.get(x, y);
            assert!(v == 110 || v == 13, "{shot:?} at ({x}, {y}): {v}");
        }
    }
    // The finest stripes are the job's.
    let finest = shots
        .iter()
        .filter_map(|s| match s {
            Shot::Stripes {
                axis: Axis::X, bit, ..
            } => Some(*bit),
            _ => None,
        })
        .min();
    assert_eq!(finest, Some(glare.settings.finest));
    // A dim surround for the rest; a finer job has more photos and takes longer, as does one
    // with more frames to a photo.
    let mut edge = glare.clone();
    edge.settings = choose(Reason::Edge, &stats(Shares::default(), 150, 10));
    let edge_scan = edge.scan(SIZE).unwrap();
    assert!(edge_scan.render(Shot::Grey).data.iter().all(|v| *v == DIM));
    assert!(edge_scan.shots().len() > shots.len());
    let mut slow = edge.settings;
    slow.frames = 7;
    assert!(seconds(SIZE, edge.area, &slow) > seconds(SIZE, edge.area, &edge.settings));
    assert_eq!(
        Job {
            area: [700, 0, 64, 64],
            ..edge
        }
        .scan(SIZE),
        None
    );
}

#[test]
fn bounced_light_glow_flags_tile_and_uses_black_surround() {
    let clean = room(|_, _| WALL);
    // Camera 40..64, 24..48 covers projector 160..256, 96..192 (tiles (2..4, 1..3)).
    let glow = Gray::from_fn(
        CW,
        CH,
        |x, y| {
            if inside(x, y, 40, 24, 64, 48) {
                255
            } else {
                0
            }
        },
    );
    let input = Input {
        glow: Some(&glow),
        ..clean.input(&[])
    };
    let tiles = input.tiles();
    let t = tiles.at(3, 2).unwrap();
    assert!(t.shares.glow > 0.9, "{t:?}");
    assert_eq!(tiles.doubtful(3, 2), Some(Reason::Glow));
    assert_eq!(tiles.doubtful(0, 0), None);
    let jobs = candidates(&input);
    let j = job_at(&jobs, 210, 150).expect("a job on the glowing tile");
    assert_eq!(j.reason, Reason::Glow);
    assert_eq!(j.settings.surround, 0);
    assert_eq!(j.settings.low, 0);
    assert_eq!(j.settings.frames, 7);
    assert_eq!(Reason::Glow.code(), "glow");
}

#[test]
fn glare_multiplies_normalised_white_back_by_sensor_gain() {
    let mut room = room(|_, _| WALL);
    // Normalised white 128 at gain 2.0 represents clipped sensor 255; normalised 100 is 200.
    for y in 0..CH {
        for x in 0..CW {
            let i = (y * CW + x) as usize;
            room.white.data[i] = if x < CW / 2 { 128 } else { 100 };
            room.black.data[i] = 10;
        }
    }
    let with_gain_2 = Input {
        white_gain: 2.0,
        black_gain: 1.0,
        ..room.input(&[])
    };
    let tiles = with_gain_2.tiles();
    let clipped_tile = tiles.at(0, 1).unwrap();
    let bright_tile = tiles.at(tiles.cols - 1, 1).unwrap();
    assert!(
        clipped_tile.shares.glare > 0.9,
        "gain 2.0 * 128 should clip: {clipped_tile:?}"
    );
    assert_eq!(clipped_tile.white, 255);
    assert_eq!(clipped_tile.bright, 255);
    assert_eq!(
        bright_tile.shares.glare, 0.0,
        "gain 2.0 * 100 = 200 should not be glare: {bright_tile:?}"
    );
    assert_eq!(bright_tile.white, 200);
    assert_eq!(bright_tile.bright, 200);

    // At gain 1.0, normalised 128 is only 128 (never glare).
    let with_gain_1 = Input {
        white_gain: 1.0,
        black_gain: 1.0,
        ..room.input(&[])
    };
    assert_eq!(with_gain_1.tiles().at(0, 1).unwrap().shares.glare, 0.0);

    // Brightened normalised white (250) from a dark sensor (gain 0.5 -> 125) is not glare.
    for v in &mut room.white.data {
        *v = 250;
    }
    let with_gain_half = Input {
        white_gain: 0.5,
        black_gain: 1.0,
        ..room.input(&[])
    };
    let dim_tiles = with_gain_half.tiles();
    let dim_tile = dim_tiles.at(0, 1).unwrap();
    assert_eq!(dim_tile.white, 125);
    assert_eq!(dim_tile.shares.glare, 0.0);

    // Invalid gains fall back safely to 1.0 instead of producing NaN or panicking.
    for bad in [0.0, -2.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(sensor_level(128, bad), 128, "bad gain {bad}");
    }
    // Raised black gain recovers the true sensor black floor before checking GLARE_GAIN.
    for v in &mut room.white.data {
        *v = 120;
    }
    for v in &mut room.black.data {
        *v = 50;
    }
    let raised_black = Input {
        white_gain: 2.0,
        black_gain: 2.0,
        ..room.input(&[])
    };
    let rb_tiles = raised_black.tiles();
    let rb_tile = rb_tiles.at(0, 1).unwrap();
    assert_eq!((rb_tile.white, rb_tile.black), (240, 100));
    assert_eq!(rb_tile.shares.glare, 0.0);
}

#[test]
fn exposure_swing_ambient_floor_and_collapsed_decode_warn_plainly() {
    // Severe inter-frame gain jump (0.33 -> 1.35, 4.1x) warns to lock exposure.
    let swing = exposure_swing_warning(&[0.33, 1.35, 0.90, 0.0, f64::NAN]).unwrap();
    assert_eq!(swing.kind, "exposure_swing");
    assert!(swing.text.contains("Lock auto-exposure"), "{}", swing.text);
    assert!(exposure_swing_warning(&[1.0, 1.1, 1.05]).is_none());

    // Ambient room floor (black mean 31 > 20) warns to dim room lights.
    let bright_black = Gray::from_fn(16, 16, |_, _| 31);
    let floor = ambient_floor_warning(&bright_black).unwrap();
    assert_eq!(floor.kind, "ambient_floor");
    assert!(floor.text.contains("31/255"), "{}", floor.text);
    let dark_black = Gray::from_fn(16, 16, |_, _| 8);
    assert!(ambient_floor_warning(&dark_black).is_none());

    // Collapsed decode (3.6% valid decode, missing lens fit) warns plainly.
    let collapsed = collapsed_decode_warning(0.036, false).unwrap();
    assert_eq!(collapsed.kind, "collapsed_decode");
    assert!(collapsed.text.contains("3.6 %"), "{}", collapsed.text);
    assert!(
        collapsed.text.contains("lens calibration failed"),
        "{}",
        collapsed.text
    );
    assert!(collapsed_decode_warning(0.85, false).is_none());

    // Combined helper surfaces all three on a broken virtual-camera scan.
    let all = scan_quality_warnings(&[0.26, 0.81], &bright_black, 0.036, false);
    assert_eq!(all.len(), 3);
}

#[test]
fn clean_coarse_band_stripe_edge_is_not_doubtful_while_noisy_reading_is() {
    use crate::reading_error::{ReadingError, KIND_FIT};
    let r = room(|x, y| {
        if inside(x, y, 16, 16, 64, 48) {
            Px { band: 3, ..WALL }
        } else {
            WALL
        }
    });
    // Without errors, band 3 counts as coarse (bit-identical fallback).
    let by_band = r.input(&[]).tiles();
    let clean_tile_band = by_band.at(2, 1).unwrap();
    assert!(
        clean_tile_band.shares.coarse > 0.9,
        "band-only fallback must still mark band 3 coarse: {clean_tile_band:?}"
    );

    // With an error layer: left half of the band-3 patch is a clean stripe edge (low sigma),
    // right half is a dark noisy reading (high sigma + wrong probability).
    let mut err_data = Vec::with_capacity((CW * CH) as usize * 4);
    for y in 0..CH {
        for x in 0..CW {
            let re = if inside(x, y, 16, 16, 32, 48) {
                ReadingError {
                    sigma: [0.3, 0.3],
                    wrong: 0.0,
                    reason: KIND_FIT,
                }
            } else if inside(x, y, 32, 16, 64, 48) {
                ReadingError {
                    sigma: [3.2, 2.8],
                    wrong: 0.35,
                    reason: KIND_FIT,
                }
            } else {
                ReadingError {
                    sigma: [0.1, 0.1],
                    wrong: 0.0,
                    reason: KIND_FIT,
                }
            };
            err_data.extend(re.encode());
        }
    }
    let errors = Rgba {
        width: CW,
        height: CH,
        data: err_data,
    };
    let with_errors = Input {
        errors: Some(&errors),
        ..r.input(&[])
    };
    let tiles = with_errors.tiles();
    // Tile (1, 1) covers projector x=64..128 (cam x=16..32): clean stripe edge.
    let crisp = tiles.at(1, 1).unwrap();
    assert_eq!(
        crisp.shares.coarse, 0.0,
        "clean stripe edge should not be coarse: {crisp:?}"
    );
    assert_eq!(tiles.doubtful(1, 1), None);
    // Tile (2, 1) covers projector x=128..192 (cam x=32..48): noisy reading.
    let noisy = tiles.at(2, 1).unwrap();
    assert!(
        noisy.shares.coarse > 0.9,
        "noisy reading should be coarse: {noisy:?}"
    );
    assert_eq!(tiles.doubtful(2, 1), Some(Reason::Coarse));
}
