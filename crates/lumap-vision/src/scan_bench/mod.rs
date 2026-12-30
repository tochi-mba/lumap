//! The scan bench: random drawn rooms whose sides are known, photographed with a phone camera's
//! faults, put through the scan's own decoder and finder, and scored against the truth. It
//! answers one question: did a change make scans better? Nothing here is part of a scan.
//!
//! `cargo xtask scan-bench` prints the table for many rooms; a few small ones run with the
//! tests. One number makes a room ([`Room::random`]) and its photos, and only `+ - * /`, square
//! roots and rounding are used to draw them (never `sin`, `exp` or `powf`, whose last digit
//! differs between systems), so the same number gives the same photos everywhere.
//!
//! **Drawn** ([`room`], [`photo`]): a wall, boxes, shelves, picture frames and painted panels in
//! metres, with depth, so things hide and shade what is behind them; a projector that is off to
//! one side, leans, and has a squashed picture; its blur by distance; the room's own light; the
//! camera's lens bend, blur, darker corners, exposure a little off in each photo, noise that is
//! new in every frame, brightness curve and clipping. A photo is the median of three frames, as
//! in a scan.
//!
//! **The cameras people really have** ([`real`], [`film`]): the same rooms at a real camera's
//! size and through its other faults, for a good webcam, a phone on its side or upright, an
//! action camera, a burnt wall and a dim projector ([`Preset`]). Their exposure follows the
//! picture, their light burns, bounces and glows, their frames are sharpened and compressed with
//! 8x8 block ghosts of the previous frame (plus opt-in frame freeze and subpixel picture slide).
//! The paint in their rooms is uneven, and a face half behind another is held against its part
//! in sight. This is what a change to the scan is judged by (`cargo xtask scan-bench --cameras`);
//! [`report`] says how much each of them reads and finds, and [`guard`] compares a run against a
//! saved baseline file.
//!
//! **Not drawn yet**, so the bench says nothing about it: late frames, a phone that treats parts
//! of the picture differently, a wide-angle lens, gloss, patterned paint, round things, a side
//! wall, a lamp's own shadows.
//!
//! **Scored** ([`score`]): the outlines `find::from_camera` offers, after the decoder and the
//! map's median filter, as `ScanData::build` runs them. Not the careful scan, close-ups, a
//! person's edits or the check on the wall. Nor what a scan does to have better photos: setting
//! the camera, waiting for it to settle, a dimmer light on a burnt wall, taking a photo again.
//! Every photo is taken once, so the cameras show what the reading and the finder make of bad
//! photos, not how often a scan gets them.

mod beam;
mod bounce;
pub mod film;
mod grain;
pub mod guard;
mod jpeg;
pub mod photo;
pub mod real;
pub mod report;
pub mod room;
pub mod score;
mod stamp;

pub use film::Film;
pub use photo::{Camera, Shoot};
pub use real::{Preset, Real};
pub use report::Report;
pub use room::{Eye, Face, Paint, Room, Thing};
pub use score::{Kind, Table};

use crate::correspondence::Correspondence;
use crate::find::{self, FindSettings};
use crate::graycode::{DecodeSettings, Decoder, GrayCode};
use crate::reach::Reach;
use lumap_core::geom::Vec2;

/// How large the pictures are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizes {
    /// The camera's, in pixels.
    pub camera: (u32, u32),
    /// The projector's.
    pub projector: (u32, u32),
}

impl Sizes {
    /// Quick enough for the test run, which is not optimised.
    pub const TINY: Self = Self {
        camera: (240, 135),
        projector: (320, 180),
    };
    /// A few seconds a room when optimised.
    pub const SMALL: Self = Self {
        camera: (320, 180),
        projector: (480, 270),
    };
    /// As on a real rig: a phone's video and a full HD projector.
    pub const FULL: Self = Self {
        camera: (1280, 720),
        projector: (1920, 1080),
    };
}

/// What the scan made of a room.
#[derive(Debug, Clone)]
pub struct Scanned {
    /// The outlines found, in projector pixels.
    pub outlines: Vec<Vec<Vec2>>,
    /// The map from the camera to the projector.
    pub map: Correspondence,
}

/// Photographs every pattern of a scan in `shoot`'s room, decodes the photos and finds the
/// surfaces, by the calls a scan makes.
#[must_use]
pub fn scan(shoot: &Shoot<'_>) -> Scanned {
    let (cam, proj) = (shoot.room.camera.size, shoot.room.projector.size);
    let code = GrayCode::new(proj.0, proj.1);
    let mut decoder = Decoder::new(&code, cam.0, cam.1);
    // The first pattern is white: its photo is the one the finder looks at, in colour.
    let mut color = crate::Rgba::default();
    for (i, frame) in code.frames().iter().enumerate() {
        let picture = code.render(frame);
        if i == 0 {
            color = shoot.color(&picture, 0);
            decoder.add(0, &crate::Gray::from_rgba(&color));
        } else {
            decoder.add(i, &shoot.grey(&picture, i as u64));
        }
    }
    found(&decoder, &color)
}

/// What the scan makes of its photos.
fn found(decoder: &Decoder, color: &crate::Rgba) -> Scanned {
    let mut map = decoder.finish(&DecodeSettings::default()).correspondence;
    map.median_filter();
    let planes = crate::facets::Planes::find(&map, None, None).filter(|p| p.share >= 0.60);
    let outlines =
        find::from_camera_with_planes(color, &map, &FindSettings::default(), None, planes.as_ref())
            .into_iter()
            .map(|s| s.points)
            .collect();
    Scanned { outlines, map }
}

/// [`scan`] through a real camera. An outline that only follows the border of the light is no
/// surface, and is left out as `ScanData` does.
#[must_use]
pub fn scan_film(mut film: Film<'_>) -> Scanned {
    let (cam, proj) = (film.room.camera.size, film.room.projector.size);
    let code = GrayCode::new(proj.0, proj.1);
    let mut decoder = Decoder::new(&code, cam.0, cam.1);
    let mut color = crate::Rgba::default();
    for (i, frame) in code.frames().iter().enumerate() {
        if i == 0 {
            color = film.color(frame, 0);
            decoder.add(0, &crate::Gray::from_rgba(&color));
        } else {
            decoder.add(i, &film.grey(frame, i as u64));
        }
    }
    // Reading full-size photos takes much memory, and what drew them is no longer needed.
    drop(film);
    let mut scanned = found(&decoder, &color);
    let reach = Reach::of_scan(&scanned.map, &scanned.map.invert());
    scanned.outlines.retain(|o| !reach.is_outline(o));
    scanned
}

/// Scans and scores room number `seed` through `camera`.
#[must_use]
pub fn run_real(seed: u64, camera: Real, projector: (u32, u32)) -> Report {
    let mut report = Report::default();
    if let Some(room) = camera.room(seed, projector) {
        let scanned = scan_film(Film::new(&room, camera));
        report.add(&room, &scanned);
    } else {
        report.table.impossible = 1;
    }
    report
}

/// Scans and scores the rooms made from `seeds`, each with a camera of its own, or all with
/// [`Camera::PERFECT`] when `clean`: the difference is what the camera's faults cost.
#[must_use]
pub fn run(seeds: impl IntoIterator<Item = u64>, sizes: Sizes, clean: bool) -> Table {
    let mut table = Table::default();
    for seed in seeds {
        let Some((room, camera)) = Room::random(seed, sizes) else {
            table.impossible += 1;
            continue;
        };
        let shoot = Shoot::new(&room, if clean { Camera::PERFECT } else { camera });
        table.add(&room, &scan(&shoot));
    }
    table
}

#[cfg(test)]
mod real_tests;
#[cfg(test)]
mod tests;
