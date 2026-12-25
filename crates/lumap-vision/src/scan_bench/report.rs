//! What each kind of camera came to: how much of the lit wall lumap reads through it, how
//! finely and how rightly, and which of the drawn faces it finds.

use super::real::Preset;
use super::room::Room;
use super::score::{self, share, through, Against};
use super::{Scanned, Table};
use crate::correspondence::Correspondence;
use crate::testroom::add;
use lumap_core::geom::Vec2;
use std::fmt::Write as _;

/// The widest band, in projector pixels, of a reading that is called fine.
pub const FINE: f64 = 8.0;

/// The offers a person sees first: their number is told beside that of all of them.
pub const FIRST: usize = 6;

/// How well the map was read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reading {
    /// Places of the photo that the projector lights.
    pub lit: usize,
    /// Those with a reading.
    pub read: usize,
    /// Those whose reading is right and no wider than [`FINE`].
    pub fine: usize,
    /// Readings anywhere in the photo, in the light or out of it.
    pub readings: usize,
    /// Those further from the truth than their own band and a camera pixel allow.
    pub wrong: usize,
}

impl Reading {
    /// Compares `map` with where the light in `room` really came from, at every third pixel each
    /// way. A pixel on the border of two things may have read either.
    #[must_use]
    pub fn of(room: &Room, map: &Correspondence) -> Self {
        let mut out = Self::default();
        let spare = pixel_width(room).max(2.0);
        let hit_at = |p: Vec2| {
            room.seen(p)
                .and_then(|hit| room.lit(&hit).map(|t| (hit.face, t)))
        };
        for y in (1..map.cam_h).step_by(3) {
            for x in (1..map.cam_w).step_by(3) {
                let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let here = hit_at(p);
                out.lit += usize::from(here.is_some());
                let Some(read) = map.get(x, y) else { continue };
                let band = Correspondence::band_width(map.band((y * map.cam_w + x) as usize));
                let near = |t: Vec2| {
                    let off = read - t;
                    off.x.abs().max(off.y.abs()) <= band / 2.0 + spare
                };
                let right = here.is_some_and(|(_, t)| near(t))
                    || (0..9u32).any(|k| {
                        let by = Vec2::new(f64::from(k % 3) - 1.0, f64::from(k / 3) - 1.0);
                        hit_at(p + by)
                            .is_some_and(|(face, t)| here.is_none_or(|(f, _)| face != f) && near(t))
                    });
                out.readings += 1;
                out.wrong += usize::from(!right);
                out.read += usize::from(here.is_some());
                out.fine += usize::from(here.is_some() && right && band <= FINE);
            }
        }
        out
    }

    fn join(&mut self, other: Self) {
        self.lit += other.lit;
        self.read += other.read;
        self.fine += other.fine;
        self.readings += other.readings;
        self.wrong += other.wrong;
    }
}

/// How many projector pixels a camera pixel covers on the wall, in the middle of the picture.
fn pixel_width(room: &Room) -> f64 {
    let [left, top, wide, high] = room.camera.view().map(f64::from);
    let middle = Vec2::new(left + wide / 2.0, top + high / 2.0);
    let on_wall = |p: Vec2| {
        let ray = room.camera.ray(p);
        let t = room.faces[0].reach(room.camera.at, ray)?;
        room.projector.pixel(add(room.camera.at, ray, t))
    };
    let ends = (on_wall(middle), on_wall(middle + Vec2::new(1.0, 0.0)));
    ends.0.zip(ends.1).map_or(1.0, |(a, b)| a.distance(b))
}

/// What one kind of camera came to in some rooms.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    /// The faces, sides and corners found.
    pub table: Table,
    /// The map.
    pub reading: Reading,
    /// Faces the first [`FIRST`] offers of a room stand for.
    pub first_found: usize,
    /// Those of the first offers that stand for none.
    pub first_extra: usize,
}

impl Report {
    /// Adds what was scanned in `room`. A face half behind another thing is held against its
    /// part in sight.
    pub fn add(&mut self, room: &Room, scanned: &Scanned) {
        self.table.add_against(room, scanned, Against::InSight);
        let (found, extra) = score::first(room, scanned, FIRST, Against::InSight);
        self.first_found += found;
        self.first_extra += extra;
        self.reading.join(Reading::of(room, &scanned.map));
    }

    /// Adds the rooms of `other`.
    pub fn join(&mut self, other: Self) {
        self.table.join(other.table);
        self.first_found += other.first_found;
        self.first_extra += other.first_extra;
        self.reading.join(other.reading);
    }

    /// The share of the lit places that are read, of those the share that is fine, and of all
    /// readings the share that is wrong, in per cent.
    #[must_use]
    pub fn shares(&self) -> [f64; 3] {
        let r = &self.reading;
        [
            share(r.read, r.lit),
            share(r.fine, r.read),
            share(r.wrong, r.readings),
        ]
    }

    /// The corner error of the faces found, in camera pixels: the middle one and the worst tenth.
    fn corners(&self) -> [String; 2] {
        [0.5, 0.9].map(|part| {
            through(self.table.corners.iter().copied(), part)
                .map_or_else(|| "-".into(), |v| format!("{v:.2}"))
        })
    }

    /// Its line of the table under [`HEADING`], called `name`.
    #[must_use]
    pub fn row(&self, name: &str) -> String {
        let [read, fine, wrong] = self.shares();
        let [middle, worst] = self.corners();
        let t = &self.table;
        format!(
            "{name:<18}{read:6.1} %{fine:6.1} %{wrong:6.1} %{:7}{:7}{:7}{:7}{:7}{middle:>9}{worst:>7}",
            t.faces, self.first_found, self.first_extra, t.faces_found, t.spare
        )
    }
}

/// The heading of the lines [`Report::row`] gives.
pub const HEADING: &str = concat!(
    "\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20read\x20\x20\x20\x20fine\x20\x20\x20wrong\x20\x20faces",
    "\x20\x20\x20first 6 offers\x20\x20all 12 offers\x20\x20\x20corner, px\n",
    "camera\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20\x20of lit of read\x20\x20of all\x20\x20drawn",
    "\x20\x20found\x20\x20extra\x20\x20found\x20\x20extra\x20\x20\x20middle\x20\x20worst"
);

/// The table of several cameras, and under it one line that holds all of it, for comparing two
/// runs of the same rooms (`rooms` says which). `found 3+2` is three among the first six offers
/// of a room and two more among the rest.
#[must_use]
pub fn table(rooms: &str, reports: &[(Preset, Report)]) -> String {
    let mut out = format!("{HEADING}\n");
    let mut line = format!("to compare: rooms {rooms}");
    let mut all = Report::default();
    let short = |name: &str, r: &Report| {
        let [read, fine, wrong] = r.shares();
        format!(
            "; {name} {read:.1}/{fine:.1}/{wrong:.1} found {}+{} extra {}+{} corner {}",
            r.first_found,
            r.table.faces_found.saturating_sub(r.first_found),
            r.first_extra,
            r.table.spare.saturating_sub(r.first_extra),
            r.corners()[0]
        )
    };
    for (preset, report) in reports {
        let _ = writeln!(out, "{}", report.row(preset.name()));
        line += &short(preset.name(), report);
        all.join(report.clone());
    }
    let _ = writeln!(out, "{}", all.row("all of them"));
    out + &line + &short("all", &all)
}
