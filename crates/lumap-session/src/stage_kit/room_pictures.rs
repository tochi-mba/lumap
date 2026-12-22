//! The two pictures of the room a Complete Game Kit can carry, both the size of the stage canvas
//! and both off until asked for: `depth.png`, how far each thing stands out from the wall, and
//! `room.jpg`, the photo the room scan took. The photo shows somebody's home, so it is written
//! only when [`KitPacks::room_photo`] says so, and the app asks once more before it does.

use super::film_kit::surface_corners_vec2;
use super::KitPacks;
use crate::scan::room3d::Room3d;
use crate::scan::ScanData;
use anyhow::Context;
use lumap_core::game::{stage_point_for_output, StageKit};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::project::Project;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The depth picture's name in the kit.
pub const DEPTH_FILE: &str = "depth.png";
/// The room photo's name in the kit.
pub const PHOTO_FILE: &str = "room.jpg";
/// Why there is neither picture without a scan.
pub const SCAN_FIRST: &str = "Scan the room first";
/// Why there is no depth picture when one place saw the room.
pub const ONE_PLACE: &str = "This scan has no depth. Scan from a second place to get it.";

/// The grey of the wall itself, in the middle: nearer the viewer is brighter, 0 is not known.
const WALL_GREY: u16 = 32_768;
/// How many greys one width of the projector's picture is.
const GREYS_A_WIDTH: f32 = 65_534.0;

/// The scan of one projector the game plays on, with what it knows of the room's depth.
#[derive(Debug, Clone)]
pub struct RoomScan {
    /// The projector.
    pub output: String,
    /// Its scan.
    pub scan: Arc<ScanData>,
    /// How far things stand off the wall, when that is known.
    pub depth: Room3d,
}

/// Why `scans` give no photo of the room, or `None` when they do.
#[must_use]
pub fn no_photo(scans: &[RoomScan]) -> Option<String> {
    let has = |s: &RoomScan| s.scan.photo.width > 0 && s.scan.photo.is_consistent();
    (!scans.iter().any(has)).then(|| SCAN_FIRST.to_string())
}

/// Why `scans` give no depth picture (yet), or `None` when they do.
#[must_use]
pub fn no_depth(scans: &[RoomScan]) -> Option<String> {
    if scans.is_empty() {
        return Some(SCAN_FIRST.to_string());
    }
    // One projector still being worked out would be missing from the picture.
    if let Some(s) = scans.iter().find(|s| s.depth == Room3d::Working) {
        return Some(s.depth.says());
    }
    if scans.iter().any(|s| matches!(s.depth, Room3d::Known(_))) {
        return None;
    }
    let why = scans.iter().find_map(|s| match &s.depth {
        Room3d::NotKnown(why) => Some(format!("This scan has no depth: {}.", why.says())),
        _ => None,
    });
    Some(why.unwrap_or_else(|| ONE_PLACE.to_string()))
}

impl crate::Editor {
    /// The scans of the projectors the game plays on. The first time this is asked of a scan
    /// made from two places, its depth starts being worked out on a thread.
    #[must_use]
    pub fn kit_room_scans(&self) -> Vec<RoomScan> {
        let project = &self.project;
        let only = project.game_surface().and_then(|id| project.surface(id));
        // As the stage has it: with every projector off, it is laid out over all of them.
        let any_on = project.outputs.iter().any(|o| o.enabled);
        project
            .outputs
            .iter()
            .filter(|o| only.map_or(o.enabled || !any_on, |s| s.output == o.id))
            .filter_map(|o| {
                let scan = self.scans.get(&o.id)?;
                Some(RoomScan {
                    output: o.id.clone(),
                    depth: scan.room3d(),
                    scan,
                })
            })
            .collect()
    }
}

/// The pictures of the room one export asked for, drawn before anything is written.
pub(super) struct RoomPictures {
    depth: Option<image::ImageBuffer<image::Luma<u16>, Vec<u16>>>,
    photo: Option<image::RgbImage>,
}

impl RoomPictures {
    /// Draws what `packs` asks for; an error says why a picture it asks for cannot be made.
    pub(super) fn draw(
        project: &Project,
        kit: &StageKit,
        packs: KitPacks,
        scans: &[RoomScan],
    ) -> anyhow::Result<Self> {
        let depth = packs
            .room_depth
            .then(|| depth_picture(project, kit, scans))
            .transpose()?;
        let photo = packs
            .room_photo
            .then(|| photo_picture(project, kit, scans))
            .transpose()?;
        Ok(Self { depth, photo })
    }

    /// Writes them into `dir` and gives back what was written.
    pub(super) fn save(&self, dir: &Path) -> anyhow::Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        if let Some(depth) = &self.depth {
            let path = dir.join(DEPTH_FILE);
            depth
                .save(&path)
                .with_context(|| format!("writing {}", path.display()))?;
            files.push(path);
        }
        if let Some(photo) = &self.photo {
            let path = dir.join(PHOTO_FILE);
            photo
                .save(&path)
                .with_context(|| format!("writing {}", path.display()))?;
            files.push(path);
        }
        Ok(files)
    }
}

/// How far everything stands off the wall, as 16-bit grey on the stage canvas.
fn depth_picture(
    project: &Project,
    kit: &StageKit,
    scans: &[RoomScan],
) -> anyhow::Result<image::ImageBuffer<image::Luma<u16>, Vec<u16>>> {
    if let Some(why) = no_depth(scans) {
        anyhow::bail!(why);
    }
    let mut outputs = Vec::new();
    let mut grids = Vec::new();
    for s in scans {
        let Room3d::Known(room) = &s.depth else {
            continue;
        };
        if let Some(relief) = room.relief() {
            outputs.push(s.output.as_str());
            grids.push((room.cloud.width.max(1), relief));
        }
    }
    anyhow::ensure!(
        !grids.is_empty(),
        "This scan has no depth: too little of the room was seen from both places."
    );
    let greys = on_stage(project, kit, &outputs, |i, at| {
        let (across, relief) = &grids[i];
        let (x, y) = cell(at, (*across, relief.len() as u32 / across));
        relief
            .get((y * across + x) as usize)
            .copied()
            .flatten()
            .map(grey_of)
    });
    let greys = greys.into_iter().map(Option::unwrap_or_default).collect();
    image::ImageBuffer::from_raw(kit.canvas_width, kit.canvas_height, greys)
        .context("building the depth picture")
}

/// The grey of something `off` the wall, a share of the width of the projector's picture.
fn grey_of(off: f32) -> u16 {
    (f32::from(WALL_GREY) + off * GREYS_A_WIDTH)
        .round()
        .clamp(1.0, f32::from(u16::MAX)) as u16
}

/// The scans' photos on the stage canvas; black where no camera saw.
fn photo_picture(
    project: &Project,
    kit: &StageKit,
    scans: &[RoomScan],
) -> anyhow::Result<image::RgbImage> {
    if let Some(why) = no_photo(scans) {
        anyhow::bail!(why);
    }
    let shot: Vec<&RoomScan> = scans
        .iter()
        .filter(|s| s.scan.photo.is_consistent())
        .collect();
    let outputs: Vec<&str> = shot.iter().map(|s| s.output.as_str()).collect();
    let pixels = on_stage(project, kit, &outputs, |i, at| {
        let photo = &shot[i].scan.photo;
        if photo.width == 0 || photo.height == 0 {
            return None;
        }
        let (x, y) = cell(at, (photo.width, photo.height));
        let [r, g, b, a] = photo.get(x, y);
        (a > 0).then_some([r, g, b])
    });
    let bytes = pixels
        .into_iter()
        .flat_map(Option::unwrap_or_default)
        .collect();
    image::RgbImage::from_raw(kit.canvas_width, kit.canvas_height, bytes)
        .context("building the room's photo")
}

/// What `read` says for every pixel of the stage canvas, row by row: it is given the place in
/// `outputs` of a projector that lights the pixel, and where in its picture (0 to 1). Where two
/// projectors meet, the first that says something counts.
fn on_stage<T: Copy>(
    project: &Project,
    kit: &StageKit,
    outputs: &[&str],
    read: impl Fn(usize, Vec2) -> Option<T>,
) -> Vec<Option<T>> {
    let across = kit.canvas_width.max(1) as usize;
    let (w, h) = (f64::from(kit.canvas_width), f64::from(kit.canvas_height));
    let mut out = vec![None; kit.canvas_width as usize * kit.canvas_height as usize];
    for (i, output) in outputs.iter().enumerate() {
        let Some(way) = stage_to_projector(project, output) else {
            continue;
        };
        for (n, pixel) in out.iter_mut().enumerate() {
            if pixel.is_some() {
                continue;
            }
            let (x, y) = ((n % across) as f64 + 0.5, (n / across) as f64 + 0.5);
            let inside = |p: &Vec2| (0.0..1.0).contains(&p.x) && (0.0..1.0).contains(&p.y);
            *pixel = way
                .map(Vec2::new(x / w, y / h))
                .filter(inside)
                .and_then(|at| read(i, at));
        }
    }
    out
}

/// The way from the stage canvas (0 to 1) to `output`'s picture (0 to 1): the game's whole
/// picture is one surface when it has a surface to itself, and the stage else.
fn stage_to_projector(project: &Project, output: &str) -> Option<Homography> {
    if let Some(only) = project.game_surface().and_then(|id| project.surface(id)) {
        return if only.output == output {
            Homography::unit_square_to(surface_corners_vec2(only)).ok()
        } else {
            None
        };
    }
    let [x0, y0] = stage_point_for_output(project, output, [0.0, 0.0]);
    let [x1, y1] = stage_point_for_output(project, output, [1.0, 1.0]);
    let corners = |x0, y0, x1, y1| {
        [
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ]
    };
    Homography::from_points(corners(x0, y0, x1, y1), corners(0.0, 0.0, 1.0, 1.0)).ok()
}

/// The cell of a grid `size` cells across and down that `at` (0 to 1) falls in.
fn cell(at: Vec2, size: (u32, u32)) -> (u32, u32) {
    let of = |v: f64, n: u32| ((v * f64::from(n)) as u32).min(n.saturating_sub(1));
    (of(at.x, size.0), of(at.y, size.1))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::stage_kit::{write_game_kit, write_game_kit_with};
    use lumap_core::game::build_stage_kit;
    use lumap_core::project::demo_project;
    use lumap_vision::depth::{CameraPose, StereoRoomCloud};
    use lumap_vision::stereo_pose::{NotKnown, StereoPose, StereoRoom};
    use lumap_vision::Rgba;

    /// The demo show on two small projectors side by side: a stage of 320 by 90.
    fn show() -> Project {
        let mut project = demo_project();
        for o in &mut project.outputs {
            (o.width, o.height) = (160, 90);
        }
        project
    }

    /// A room whose wall is 3 m away, with a box standing half a metre off it. The picture is
    /// 2.4 m wide, so the box is 0.208 of a width nearer.
    fn room() -> StereoRoom {
        let camera = CameraPose {
            origin: [0.0; 3],
            right: [1.0, 0.0, 0.0],
            down: [0.0, -1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fx: 900.0,
            fy: 900.0,
            cx: 640.0,
            cy: 360.0,
            lens: None,
        };
        let points = (0..160 * 90)
            .map(|i| {
                let (x, y) = (i % 160, i / 160);
                let on_box = (90..130).contains(&x) && (35..80).contains(&y);
                let off = if on_box { 0.5 } else { 0.0 };
                let at = [f64::from(x), f64::from(y)].map(|v| v * 0.015);
                Some([at[0] - 1.2, 0.7 - at[1], 3.0 - off])
            })
            .collect();
        StereoRoom {
            pose: StereoPose {
                a: camera,
                b: camera,
                error_px: 0.1,
            },
            cloud: StereoRoomCloud {
                width: 160,
                height: 90,
                points,
            },
            metres: None,
        }
    }

    /// A scan of the left projector whose photo is red up to `red` hundredths across, then blue.
    fn scanned(depth: Room3d, red: u32) -> RoomScan {
        let mut scan = crate::scan::leaning_scan("left");
        scan.photo = Rgba::from_fn(100, 50, |x, _| {
            if x < red {
                [220, 20, 20, 255]
            } else {
                [20, 20, 220, 255]
            }
        });
        RoomScan {
            output: "left".into(),
            scan: Arc::new(scan),
            depth,
        }
    }

    #[test]
    fn the_kit_holds_the_depth_and_the_photo_only_when_asked() {
        let project = show();
        let kit = build_stage_kit(&project);
        assert_eq!((kit.canvas_width, kit.canvas_height), (320, 90));
        let scans = [scanned(Room3d::Known(Arc::new(room())), 50)];

        // Every pack, and still no picture of the room.
        let plain = tempfile::tempdir().unwrap();
        write_game_kit_with(&project, &kit, plain.path(), KitPacks::ALL, &scans).unwrap();
        assert!(plain.path().join("stage.json").is_file());
        assert!(!plain.path().join(DEPTH_FILE).exists());
        assert!(!plain.path().join(PHOTO_FILE).exists());

        let dir = tempfile::tempdir().unwrap();
        let both = KitPacks {
            room_depth: true,
            room_photo: true,
            ..KitPacks::NONE
        };
        let report = write_game_kit_with(&project, &kit, dir.path(), both, &scans).unwrap();
        for name in [DEPTH_FILE, PHOTO_FILE] {
            assert!(report.files.contains(&dir.path().join(name)), "{name}");
            let readme = std::fs::read_to_string(dir.path().join("README.md")).unwrap();
            assert!(readme.contains(&format!("`{name}`")), "{readme}");
        }

        let depth = image::open(dir.path().join(DEPTH_FILE)).unwrap();
        assert_eq!(depth.color(), image::ColorType::L16);
        let depth = depth.into_luma16();
        assert_eq!(depth.dimensions(), (320, 90));
        let grey = |x, y| i32::from(depth.get_pixel(x, y)[0]);
        assert!((grey(20, 20) - 32_768).abs() < 100, "{}", grey(20, 20));
        assert!((grey(110, 57) - 46_421).abs() < 300, "{}", grey(110, 57));
        assert_eq!(grey(250, 50), 0, "the right projector has no scan");

        let photo = image::open(dir.path().join(PHOTO_FILE)).unwrap().to_rgb8();
        assert_eq!(photo.dimensions(), (320, 90));
        let [r, _, b] = photo.get_pixel(40, 45).0;
        assert!(r > 150 && b < 90, "the left half of the photo: {r} {b}");
        let [r, _, b] = photo.get_pixel(120, 45).0;
        assert!(b > 150 && r < 90, "the right half of the photo: {r} {b}");
        assert!(photo.get_pixel(250, 45).0.iter().all(|c| *c < 20));
    }

    #[test]
    fn a_picture_that_cannot_be_made_says_why_and_nothing_is_written() {
        let project = show();
        let kit = build_stage_kit(&project);
        let dir = tempfile::tempdir().unwrap();
        let depth_only = KitPacks {
            room_depth: true,
            ..KitPacks::NONE
        };
        let photo_only = KitPacks {
            room_photo: true,
            ..KitPacks::NONE
        };
        for packs in [depth_only, photo_only] {
            let err = write_game_kit(&project, &kit, dir.path(), packs).unwrap_err();
            assert_eq!(err.to_string(), SCAN_FIRST);
        }
        let refused = |depth: Room3d| {
            let scans = [scanned(depth, 50)];
            assert_eq!(no_photo(&scans), None, "the photo is there all the same");
            write_game_kit_with(&project, &kit, dir.path(), depth_only, &scans)
                .unwrap_err()
                .to_string()
        };
        assert_eq!(refused(Room3d::OneView), ONE_PLACE);
        assert_eq!(refused(Room3d::Working), Room3d::Working.says());
        let flat = refused(Room3d::NotKnown(NotKnown::Flat));
        assert!(flat.contains("one flat wall"), "{flat}");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_game_with_one_surface_to_itself_gets_that_surface_corner_to_corner() {
        let mut project = show();
        // The wall starts 3 to 5 hundredths into the projector's picture, past the red strip.
        let scans = [scanned(Room3d::OneView, 3)];
        let photo = KitPacks {
            room_photo: true,
            ..KitPacks::NONE
        };
        let left_edge = |project: &Project| {
            let dir = tempfile::tempdir().unwrap();
            let kit = build_stage_kit(project);
            write_game_kit_with(project, &kit, dir.path(), photo, &scans).unwrap();
            let picture = image::open(dir.path().join(PHOTO_FILE)).unwrap().to_rgb8();
            assert_eq!(picture.dimensions(), (kit.canvas_width, kit.canvas_height));
            let [r, _, b] = picture.get_pixel(0, 45).0;
            (r, b)
        };
        let (r, b) = left_edge(&project);
        assert!(r > b, "the whole stage begins with the strip: {r} {b}");
        project.game.surface_id = Some("wall-left".into());
        let (r, b) = left_edge(&project);
        assert!(b > r, "the wall alone begins past it: {r} {b}");
    }
}
