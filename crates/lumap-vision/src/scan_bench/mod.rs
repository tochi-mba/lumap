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
//! **Not drawn yet**, so the bench says nothing about it: compression and its ghosts, sharpening,
//! late and frozen frames, a picture that slides or an exposure that follows it, light bounced
//! between things, patterned paint, round things, a side wall, a lamp's own shadows. Gloss is only
//! in [`Room::cupboard`]: the random rooms have none.
//!
//! **Scored** ([`score`]): the outlines `find::from_camera` offers, after the decoder and the
//! map's median filter, as `ScanData::build` runs them. Not the careful scan, close-ups, a
//! person's edits or the check on the wall.

pub mod photo;
pub mod room;
pub mod score;

pub use photo::{Camera, Shoot};
pub use room::{Eye, Face, Paint, Room, Thing};
pub use score::{Kind, Table};

use crate::correspondence::Correspondence;
use crate::find::{self, FindSettings};
use crate::graycode::{DecodeSettings, Decoder, GrayCode};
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
    let mut map = decoder.finish(&DecodeSettings::default()).correspondence;
    map.median_filter();
    let outlines = find::from_camera(&color, &map, &FindSettings::default())
        .into_iter()
        .map(|s| s.points)
        .collect();
    Scanned { outlines, map }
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
        table.add(&room, &shoot, &scan(&shoot));
    }
    table
}

#[cfg(test)]
mod tests;
