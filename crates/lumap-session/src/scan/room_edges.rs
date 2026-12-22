//! The room's edges in a scan: found again whenever the scan learns how sharp the projector
//! is, and the part of the camera's photo to show them on; and the projector's reach, the part
//! of its picture the camera read, whose border is never one of the room's edges (see
//! [`lumap_vision::reach`]).

use super::ScanData;
use lumap_vision::reach::{camera_px, decoded, Reach, Sight};
use lumap_vision::room_features::{self, Scanned};
use lumap_vision::Rgba;

/// The room left round what the projector lights when its part of the photo is shown.
const MARGIN: f64 = 0.04;

impl ScanData {
    /// Finds the edges worth lighting in what the scan knows now.
    pub(super) fn find_room_edges(&mut self) {
        let sharp = (self.sharp.width, self.sharp.height) == (self.corr.cam_w, self.corr.cam_h);
        let reach = Reach::of_scan(&self.corr, &self.map);
        self.features = room_features::extract(&Scanned {
            white: &self.white,
            black: &self.black,
            corr: &self.corr,
            wall: self.wall.as_ref(),
            sharp: sharp.then_some(&self.sharp),
            reach: Some(&reach),
            lens: self.lens(),
        });
    }

    /// The projector's reach at `size` (the size room effects draw at): what every one of them
    /// fades to nothing before. What any camera of the scan read counts: a part of the picture
    /// only a second camera saw stays lit. The whole picture when the scan read nothing.
    #[must_use]
    pub fn reach_at(&self, size: (u32, u32)) -> Reach {
        let mut sight = self.wall_sight();
        for v in self.views.values() {
            sight.join(&Sight::of_map(&v.map, (v.corr.cam_w, v.corr.cam_h)));
        }
        self.reach_of(&sight, size)
    }

    /// Whether the cameras read so little of the projector's picture that where its light ends
    /// cannot be told ([`lumap_vision::reach::READ_SHARE`]).
    #[must_use]
    pub fn light_end_unknown(&self) -> bool {
        self.reach_at((self.map.proj_w, self.map.proj_h)).whole
    }

    /// The reach of the wall camera alone at `size`. The scan's edges, steps and shadows all
    /// come from its photo, so they end where it stopped reading, whatever another camera saw.
    pub(crate) fn wall_reach_at(&self, size: (u32, u32)) -> Reach {
        self.reach_of(&self.wall_sight(), size)
    }

    fn wall_sight(&self) -> Sight {
        Sight::of_map(&self.map, (self.corr.cam_w, self.corr.cam_h))
    }

    fn reach_of(&self, sight: &Sight, size: (u32, u32)) -> Reach {
        let (sx, sy) = (
            self.map.proj_w as f32 / size.0.max(1) as f32,
            self.map.proj_h as f32 / size.1.max(1) as f32,
        );
        let across = camera_px(&self.corr, &decoded(&self.map)) / sx.max(sy).max(1e-6);
        Reach::of_sight(&sight.resized(size), size, across)
    }

    /// Keeps how sharp the projector is at each camera pixel, and judges the room's edges
    /// again with it: light on one out of focus is only a smear.
    pub fn set_sharp(&mut self, sharp: Rgba) {
        self.sharp = sharp;
        if self.sharp.width > 0 {
            self.find_room_edges();
        }
    }

    /// The part of the camera's photo the projector lights, with a little round it: left,
    /// top, right and bottom as shares of the photo. All of it when that is not known.
    #[must_use]
    pub fn lit_frame(&self) -> [f64; 4] {
        let (w, h) = (f64::from(self.corr.cam_w), f64::from(self.corr.cam_h));
        let Some([l, t, r, b]) = self.lit.map(|b| b.map(f64::from)) else {
            return [0.0, 0.0, 1.0, 1.0];
        };
        if w < 1.0 || h < 1.0 || r - l < 8.0 || b - t < 8.0 {
            return [0.0, 0.0, 1.0, 1.0];
        }
        let m = MARGIN * (r - l).max(b - t);
        [
            ((l - m) / w).clamp(0.0, 1.0),
            ((t - m) / h).clamp(0.0, 1.0),
            ((r + m) / w).clamp(0.0, 1.0),
            ((b + m) / h).clamp(0.0, 1.0),
        ]
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::scan::data::LensInfo;
    use lumap_core::geom::Vec2;
    use lumap_vision::lens::{LensDistortion, LensFit, LensSource};
    use lumap_vision::testroom::DrawnRoom;
    use lumap_vision::{screen, Rgba};

    #[test]
    fn the_photo_is_cut_to_what_the_projector_lights() {
        let mut scan = crate::scan::leaning_scan("left");
        scan.lit = Some([40, 20, 120, 70]);
        let [l, t, r, b] = scan.lit_frame();
        assert!((l - (40.0 - 3.2) / 160.0).abs() < 1e-9, "{l}");
        assert!((r - (120.0 + 3.2) / 160.0).abs() < 1e-9, "{r}");
        assert!((t - (20.0 - 3.2) / 90.0).abs() < 1e-9 && (b - 73.2 / 90.0).abs() < 1e-9);
        scan.lit = None;
        assert!(scan.lit_frame().iter().eq([0.0, 0.0, 1.0, 1.0].iter()));
    }

    /// The lens the scan fitted is the one its edges are straightened with: a shelf bent along
    /// the top of the photo is one edge with it, and stops short without.
    #[test]
    fn the_edges_are_found_through_the_lens_the_scan_knows() {
        let room = DrawnRoom::high_shelf();
        let (w, h) = room.camera.size;
        let lens = LensDistortion {
            k1: 0.03,
            ..LensDistortion::identity(w, h)
        };
        let mut scan = crate::scan::drawn_scan("left", room.scan_through(&lens));
        let mut worst = |known: Option<LensDistortion>| {
            scan.stats.lens = known.map(|lens| {
                LensInfo::from(LensFit {
                    lens,
                    rms_before: 1.0,
                    rms_after: 0.2,
                    samples: 400,
                    error: 0.001,
                    from: LensSource::Edges,
                    rule: None,
                })
            });
            scan.wall = screen::wall_with_lens(&scan.corr, known.as_ref());
            scan.find_room_edges();
            let judged = room.judge(&scan.features);
            if judged.missed.is_empty() {
                judged.worst_end()
            } else {
                f64::MAX
            }
        };
        let (with, without) = (worst(Some(lens)), worst(None));
        assert!(with < 45.0, "{with}");
        assert!(without > 100.0, "{without}");
    }

    fn line(img: &mut Rgba, a: Vec2, b: Vec2, colour: [u8; 4]) {
        let n = a.distance(b).ceil().max(1.0) as u32;
        for k in 0..=n {
            let p = a.lerp(b, f64::from(k) / f64::from(n));
            if p.x >= 0.0 && p.y >= 0.0 && p.x < f64::from(img.width) && p.y < f64::from(img.height)
            {
                img.set(p.x as u32, p.y as u32, colour);
            }
        }
    }

    type Make = fn(f64) -> DrawnRoom;

    /// For people to look at after a change to the detector: each drawn room with what a scan
    /// of it finds, the sure edges green, the others yellow, what is better left dark red.
    /// Drawn only when `LUMAP_PICTURES` names a folder.
    #[test]
    fn pictures_of_what_a_scan_finds_in_the_drawn_rooms() {
        let Some(out) = std::env::var_os("LUMAP_PICTURES").map(std::path::PathBuf::from) else {
            return;
        };
        std::fs::create_dir_all(&out).unwrap();
        let rooms: [(&str, Make); 3] = [
            ("shelves", DrawnRoom::shelves),
            ("doorway", DrawnRoom::doorway),
            ("bare", DrawnRoom::bare),
        ];
        for (name, make) in rooms {
            let drawn = make(4.0).small().scan();
            let mut img = drawn.color.clone();
            let scan = crate::scan::drawn_scan("left", drawn);
            let size = Vec2::new(f64::from(img.width), f64::from(img.height));
            for f in &scan.features {
                let colour = match (f.keep_dark, f.sure) {
                    (true, _) => [255, 80, 80, 255],
                    (_, true) => [90, 255, 120, 255],
                    _ => [255, 220, 60, 255],
                };
                let at = |p: &Vec2| Vec2::new(p.x * size.x, p.y * size.y);
                for (a, b) in f.seen.iter().zip(f.seen.iter().cycle().skip(1)) {
                    line(&mut img, at(a), at(b), colour);
                }
            }
            let picture = image::RgbaImage::from_raw(img.width, img.height, img.data).unwrap();
            let file = format!("found in {name}, projector turned 4.png");
            picture.save(out.join(file)).unwrap();
        }
    }
}

#[cfg(test)]
#[path = "beam_border_tests.rs"]
mod beam_border_tests;
