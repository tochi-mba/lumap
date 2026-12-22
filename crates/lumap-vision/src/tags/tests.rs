#![allow(clippy::unwrap_used)]
//! The tag picture as a camera would see it: at a slant, blurred, noisy, darker to one side and
//! squeezed in 8 by 8 blocks as video is. Where each corner must be is known exactly.

use super::*;
use crate::features::blur;
use crate::image::Gray;
use crate::scan_bench::room::Rng;
use lumap_core::geom::Homography;

const PICTURE: (u32, u32) = (1920, 1080);
const CAMERA: (u32, u32) = (1280, 720);
/// Where the picture's corners are in the camera's: a little under half its size, at a slant.
const WALL: [Vec2; 4] = [
    Vec2::new(180.0, 90.0),
    Vec2::new(1100.0, 60.0),
    Vec2::new(1080.0, 640.0),
    Vec2::new(200.0, 600.0),
];

fn grid(dot: u32) -> TagGrid {
    TagGrid::new(PICTURE, dot).unwrap()
}

/// The box from `(x0, 0)` to `(x1, bottom)` of the projector's picture, carried to `to`.
fn carried(x0: u32, x1: u32, to: [Vec2; 4]) -> Homography {
    let (left, right) = (f64::from(x0), f64::from(x1));
    let bottom = f64::from(PICTURE.1);
    let from = [
        Vec2::new(left, 0.0),
        Vec2::new(right, 0.0),
        Vec2::new(right, bottom),
        Vec2::new(left, bottom),
    ];
    Homography::from_points(from, to).unwrap()
}

/// What a camera of `size` sees of `picture` on a wall in a dim room, before its own faults:
/// `place` says which projector pixel lights a camera position, if one does.
fn seen(size: (u32, u32), picture: &Gray, place: impl Fn(Vec2) -> Option<Vec2>) -> Gray {
    const FINE: u32 = 4;
    Gray::from_fn(size.0, size.1, |x, y| {
        let mut sum = 0.0;
        for k in 0..FINE * FINE {
            let part = |i: u32| (f64::from(i) + 0.5) / f64::from(FINE);
            let at = Vec2::new(f64::from(x) + part(k % FINE), f64::from(y) + part(k / FINE));
            let lit = place(at).filter(|p| {
                p.x >= 0.0
                    && p.y >= 0.0
                    && p.x < f64::from(picture.width)
                    && p.y < f64::from(picture.height)
            });
            sum += lit.map_or(0.0, |p| f64::from(picture.get(p.x as u32, p.y as u32)));
        }
        let light = sum / f64::from(FINE * FINE) / 255.0;
        let falls_off = 1.0 - 0.35 * f64::from(x) / f64::from(size.0);
        (25.0 + 190.0 * light * falls_off).round() as u8
    })
}

/// The camera's own faults: `sigma` pixels of blur, noise of two levels, and, when `coarse` is
/// over 0, each 8 by 8 block kept only to steps that begin there and grow for finer detail.
fn worn(clean: &Gray, sigma: f64, coarse: f64) -> Gray {
    let mut rng = Rng::new(7);
    let mut out = blur(clean, sigma);
    for v in &mut out.data {
        *v = (f64::from(*v) + 2.0 * rng.bell()).round().clamp(0.0, 255.0) as u8;
    }
    if coarse > 0.0 {
        squeeze(&mut out, coarse);
    }
    out
}

/// Rounds the cosine waves of every whole 8 by 8 block, as JPEG and video do.
fn squeeze(photo: &mut Gray, coarse: f64) {
    let wave: [[f64; 8]; 8] = std::array::from_fn(|u| {
        std::array::from_fn(|x| {
            let turn = (2 * x + 1) as f64 * u as f64 * std::f64::consts::PI / 16.0;
            let size: f64 = if u == 0 { 0.125 } else { 0.25 };
            size.sqrt() * turn.cos()
        })
    });
    for top in (0..photo.height / 8 * 8).step_by(8) {
        for left in (0..photo.width / 8 * 8).step_by(8) {
            let mut block = [[0.0; 8]; 8];
            for (y, row) in block.iter_mut().enumerate() {
                for (x, v) in row.iter_mut().enumerate() {
                    *v = f64::from(photo.get(left + x as u32, top + y as u32)) - 128.0;
                }
            }
            let mut waves = [[0.0; 8]; 8];
            for (v, row) in waves.iter_mut().enumerate() {
                for (u, w) in row.iter_mut().enumerate() {
                    let mut sum = 0.0;
                    for (y, line) in block.iter().enumerate() {
                        for (x, value) in line.iter().enumerate() {
                            sum += wave[v][y] * wave[u][x] * value;
                        }
                    }
                    let step = coarse * (1 + u + v) as f64 / 2.0;
                    *w = (sum / step).round() * step;
                }
            }
            for y in 0..8 {
                for x in 0..8 {
                    let mut sum = 128.0;
                    for (v, row) in waves.iter().enumerate() {
                        for (u, w) in row.iter().enumerate() {
                            sum += wave[v][y] * wave[u][x] * w;
                        }
                    }
                    let v = sum.round().clamp(0.0, 255.0) as u8;
                    photo.set(left + x as u32, top + y as u32, v);
                }
            }
        }
    }
}

/// `grid`'s picture on a flat wall that lies at `wall` in a camera's picture.
fn flat(grid: &TagGrid, size: (u32, u32), wall: [Vec2; 4]) -> Gray {
    let map = carried(0, PICTURE.0, wall);
    seen(size, &grid.draw(255), |p| map.unmap(p))
}

/// How far each corner of `tags` is from where `map` puts it, in camera pixels, smallest first.
/// A tag read as another one is hundreds out.
fn misses<'a>(tags: impl IntoIterator<Item = &'a Tag>, map: &Homography) -> Vec<f64> {
    let mut out: Vec<f64> = tags
        .into_iter()
        .flat_map(|t| t.projector.into_iter().zip(t.camera))
        .map(|(p, c)| map.map(p).unwrap().distance(c))
        .collect();
    out.sort_by(f64::total_cmp);
    out
}

/// Nearly every tag of the wall at `wall` is read, and each corner is where it should be.
fn read_well(photo: &Gray, wall: [Vec2; 4]) {
    let tags = grid(DOT).read(photo);
    assert!(tags.len() >= 180, "{} of 190 tags read", tags.len());
    let misses = misses(&tags, &carried(0, PICTURE.0, wall));
    let (half, worst) = (misses[misses.len() / 2], misses[misses.len() - 1]);
    assert!(half < 0.2, "half the corners are over {half} px out");
    assert!(worst < 0.6, "a corner is {worst} px out");
}

#[test]
fn the_picture_has_the_tags_the_plan_says_and_half_of_it_is_lit() {
    let small = grid(DOT);
    assert_eq!(small.counts(), (19, 10));
    assert_eq!(grid(LARGE_DOT).counts(), (12, 6));
    assert!(TagGrid::new((99, 1080), DOT).is_none());
    assert!(TagGrid::new(PICTURE, 0).is_none());

    let picture = small.draw(200);
    assert_eq!((picture.width, picture.height), PICTURE);
    assert!(picture.data.iter().all(|&v| v == 0 || v == 200));
    let lit = picture.data.iter().filter(|&&v| v > 0).count();
    let share = lit as f64 / picture.data.len() as f64;
    assert!((0.45..0.65).contains(&share), "{share} is lit");
    // The first tag begins 10 pixels in and 40 down; its border one dot further.
    assert_eq!(picture.get(19, 49), 200);
    assert_eq!(picture.get(20, 50), 0);
}

#[test]
fn no_two_tags_look_alike_however_they_are_turned() {
    let turned = |bits: u64| {
        (0..36)
            .filter(|i| (bits >> i) & 1 == 1)
            .fold(0u64, |out, i| out | (1_u64 << ((i % 6) * 6 + 5 - i / 6)))
    };
    for size in [(1280, 720), PICTURE, (1920, 1200), (3840, 2160)] {
        for dot in [DOT, LARGE_DOT] {
            let codes = TagGrid::new(size, dot).unwrap().codes;
            for &(code, number) in &codes {
                let mut other = code;
                for turn in 0..4 {
                    for &(b, n) in &codes {
                        assert!(
                            (turn == 0 && n == number) || (other ^ b).count_ones() >= 4,
                            "tags {number} and {n} of {size:?} at {dot}, turned {turn}"
                        );
                    }
                    other = turned(other);
                }
            }
        }
    }
}

#[test]
fn a_photo_at_a_slant_gives_every_corner_to_a_fraction_of_a_pixel() {
    let clean = flat(&grid(DOT), CAMERA, WALL);
    read_well(&worn(&clean, 0.7, 0.0), WALL);
}

#[test]
fn blur_and_a_squeezed_video_picture_are_read_too() {
    let clean = flat(&grid(DOT), CAMERA, WALL);
    read_well(&worn(&clean, 1.0, 12.0), WALL);
}

#[test]
fn a_camera_on_its_side_or_upside_down_reads_the_same_tags() {
    let middle = Vec2::new(640.0, 360.0);
    for degrees in [100.0_f64, 180.0, 275.0] {
        let (s, c) = degrees.to_radians().sin_cos();
        let wall = WALL.map(|p| {
            let d = (p - middle) * 0.6;
            middle + Vec2::new(c * d.x - s * d.y, s * d.x + c * d.y)
        });
        let clean = flat(&grid(DOT), CAMERA, wall);
        read_well(&worn(&clean, 0.7, 0.0), wall);
    }
}

#[test]
fn a_small_picture_reads_the_large_tags_where_it_cannot_read_the_small_ones() {
    // The wall is a third of the picture's width: a small dot is 1.2 of its pixels.
    let wall = WALL.map(|p| Vec2::new(160.0, 90.0) + p * 0.25);
    let read = |dot: u32| {
        let grid = grid(dot);
        grid.read(&worn(&flat(&grid, (640, 360), wall), 0.6, 0.0))
    };
    let small = read(DOT);
    assert!(small.len() < 12, "{} small tags read", small.len());
    let large = read(LARGE_DOT);
    assert!(large.len() >= 12, "{} large tags read", large.len());
    let misses = misses(&large, &carried(0, PICTURE.0, wall));
    assert!(misses[misses.len() - 1] < 0.8, "{misses:?}");
}

#[test]
fn tags_beside_the_edge_of_a_box_are_read_right_and_none_bent_over_it_is_far_out() {
    // The picture folds at its middle, through the tags of column 9.
    let fold = [Vec2::new(640.0, 60.0), Vec2::new(640.0, 640.0)];
    let left = carried(
        0,
        960,
        [
            Vec2::new(180.0, 100.0),
            fold[0],
            fold[1],
            Vec2::new(180.0, 590.0),
        ],
    );
    let right = carried(
        960,
        1920,
        [
            fold[0],
            Vec2::new(1000.0, 130.0),
            Vec2::new(1000.0, 560.0),
            fold[1],
        ],
    );
    let picture = grid(DOT).draw(255);
    let clean = seen(CAMERA, &picture, |p| {
        if p.x < 640.0 {
            left.unmap(p)
        } else {
            right.unmap(p)
        }
    });
    let tags = grid(DOT).read(&worn(&clean, 0.7, 0.0));
    let column = |t: &&Tag| t.number % 19;
    let beside: Vec<&Tag> = tags.iter().filter(|t| column(t) != 9).collect();
    assert!(beside.len() >= 165, "{} of 180 read", beside.len());
    let mut out = misses(beside.iter().copied().filter(|t| column(t) < 9), &left);
    out.extend(misses(
        beside.iter().copied().filter(|t| column(t) > 9),
        &right,
    ));
    assert!(out.iter().all(|&m| m < 0.6), "{out:?}");
    // Over the fold: the left corners lie on one face and the right ones on the other.
    for tag in tags.iter().filter(|t| column(t) == 9) {
        for (i, (p, c)) in tag.projector.into_iter().zip(tag.camera).enumerate() {
            let face = if i == 0 || i == 3 { &left } else { &right };
            let miss = face.map(p).unwrap().distance(c);
            assert!(miss < 1.0, "tag {} corner {i} is {miss} px out", tag.number);
        }
    }
}

#[test]
fn a_picture_without_these_tags_gives_none() {
    let small = grid(DOT);
    // The tags of the other size, as a camera that runs late still shows them.
    let late = worn(&flat(&grid(LARGE_DOT), CAMERA, WALL), 0.7, 0.0);
    assert!(small.read(&late).is_empty());
    // Nothing, one colour, and noise.
    assert!(small.read(&Gray::new(0, 0)).is_empty());
    assert!(small.read(&Gray::new(320, 180)).is_empty());
    let mut rng = Rng::new(3);
    let mut noise = Gray::new(640, 360);
    for v in &mut noise.data {
        *v = rng.between(0.0, 256.0) as u8;
    }
    assert!(small.read(&noise).is_empty());
}

#[test]
fn a_tag_seen_twice_is_left_out() {
    let small = grid(DOT);
    let once = small.draw(255);
    assert_eq!(small.read(&once).len(), 190);
    // The first tag again, over the last one: which of the two is the real one is not known.
    let (from, to) = (small.origin(0), small.origin(189));
    let mut twice = once.clone();
    for y in 0..100 {
        for x in 0..100 {
            twice.set(to.0 + x, to.1 + y, once.get(from.0 + x, from.1 + y));
        }
    }
    let numbers: Vec<u32> = small.read(&twice).iter().map(|t| t.number).collect();
    assert_eq!(numbers, (1..189).collect::<Vec<u32>>());
}
