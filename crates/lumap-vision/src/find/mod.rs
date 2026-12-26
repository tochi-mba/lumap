//! The surfaces in a scan worth mapping, the best first.
//!
//! Three ways of looking give shapes in the camera's photo: straight edges that cross
//! (`lines`), the ground inside closed edges (`ground`), and patches of one colour with circles
//! (`patches`). Each shape is carried to the projector by the readings inside it and measured
//! ([`Weighed`]); `worth` throws out what cannot be one lit surface and puts the rest in order.
//! The same photo and readings always give the same list.

mod ground;
mod lines;
mod names;
mod outline;
mod patches;
mod weigh;
mod worth;

#[cfg(test)]
mod tests;

pub use patches::find_surfaces;
pub use weigh::{Source, Weighed};
pub use worth::{refuse_stretch, LeftOutReason, WorthTable, WORTH_TABLE};

use crate::correspondence::Correspondence;
use crate::facets::Planes;
use crate::reach::Reach;
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;

/// Shape of a suggestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestionKind {
    /// Four-corner perspective quad.
    Quad,
    /// General simplified polygon.
    Polygon,
    /// Fitted circle.
    Circle,
}
/// A ranked mapping suggestion.
#[derive(Debug, Clone)]
pub struct Suggestion {
    /// Detected shape family.
    pub kind: SuggestionKind,
    /// Outline control points in projector pixels.
    pub points: Vec<Vec2>,
    /// Confidence/ranking score in `0..=1`.
    pub score: f64,
    /// Short human-readable description.
    pub label: String,
}
/// Surface-finder limits.
#[derive(Debug, Clone, Copy)]
pub struct FindSettings {
    /// Maximum number of suggestions to return.
    pub max: usize,
    /// Minimum surface area as a fraction of the projector frame.
    pub min_area_fraction: f64,
    /// Maximum surface area as a fraction of the projector frame.
    pub max_area_fraction: f64,
}
impl Default for FindSettings {
    fn default() -> Self {
        Self {
            max: 24,
            min_area_fraction: 0.002,
            max_area_fraction: 0.85,
        }
    }
}

/// What a scan gives the finder.
#[derive(Debug, Clone, Copy)]
pub struct Scene<'a> {
    /// The camera's photo with the projector white, in colour.
    pub photo: &'a Rgba,
    /// The camera's photo with the projector black: which places its light reaches, and the
    /// edges the room's own light shows. Without it every place counts as lit.
    pub black: Option<&'a Gray>,
    /// Camera pixel to projector pixel.
    pub map: &'a Correspondence,
    /// Where the projector's light ends, in its own pixels: its border is no edge of the room.
    pub reach: Option<&'a Reach>,
}

/// Why no surface is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nothing {
    /// There is no photo, or not one of the readings' size.
    NoPhoto,
    /// The camera read none of the stripes.
    NoReadings,
    /// The photo shows no shape with a closed outline.
    NoShapes,
    /// What shapes it shows are out of the projector's light.
    Dark,
    /// They lie across things at different depths, or fit no flat surface.
    NotFlat,
}

impl Nothing {
    /// What happened and what to do about it, in plain words.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::NoPhoto => "The scan has no photo of the room. Scan again.",
            Self::NoReadings => {
                "The camera could not read the projector's stripes. Darken the room, point the \
                 camera at the light and scan again."
            }
            Self::NoShapes => {
                "The photo shows no clear edges. Turn on a little light or focus the camera and \
                 scan again, or outline a surface yourself."
            }
            Self::Dark => {
                "The things with clear edges are outside the projector's light. Turn the \
                 projector towards them, or outline a surface yourself."
            }
            Self::NotFlat => {
                "Nothing flat was clear enough to be sure of. Outline a surface yourself, or scan \
                 from a place nearer the projector."
            }
        }
    }
}

/// The surfaces found in a scan.
#[derive(Debug, Clone, Default)]
pub struct Found {
    /// The best first.
    pub offers: Vec<Suggestion>,
    /// How many of them, from the first, are worth showing at once, six at the most. The rest
    /// are less sure or small.
    pub first: usize,
    /// Why there are none, when there are none.
    pub nothing: Option<Nothing>,
}

/// Every shape in a scan with what is known of it, before any is thrown out: what the tools that
/// measure the finder look at.
#[must_use]
pub fn weigh(scene: &Scene<'_>, s: &FindSettings) -> Vec<Weighed> {
    weigh_with_errors(scene, s, None)
}

/// [`weigh`], weighing readings by each pixel's own error in `errors` where it holds one (and
/// falling back to its band bit for bit where it does not).
#[must_use]
pub fn weigh_with_errors(
    scene: &Scene<'_>,
    s: &FindSettings,
    errors: Option<&Rgba>,
) -> Vec<Weighed> {
    weigh_with_planes(scene, s, errors, None)
}

/// [`weigh_with_errors`], prepending flat-face shapes from reading-based [`Planes`] when
/// provided so geometry-only faces (such as a white box on a white wall) are included.
#[must_use]
pub fn weigh_with_planes(
    scene: &Scene<'_>,
    s: &FindSettings,
    errors: Option<&Rgba>,
    planes: Option<&Planes>,
) -> Vec<Weighed> {
    if !fits_photo(scene.photo, scene.map) {
        return Vec::new();
    }
    let mut out = planes
        .map(|p| weigh::weigh_from_planes(p, scene, s))
        .unwrap_or_default();
    out.extend(weigh::all_with_errors(scene, s, errors).0);
    out
}

/// Plain-named surface offers built directly from reading-based [`Planes`] faces.
#[must_use]
pub fn planes_offers(planes: &Planes, scene: &Scene<'_>, s: &FindSettings) -> Vec<Suggestion> {
    if s.max == 0 || !fits_photo(scene.photo, scene.map) {
        return Vec::new();
    }
    let mut offers: Vec<Suggestion> = weigh::weigh_from_planes(planes, scene, s)
        .into_iter()
        .map(|w| w.offer)
        .collect();
    offers.sort_by(|a, b| b.score.total_cmp(&a.score));
    offers.truncate(s.max);
    names::give(
        &mut offers,
        f64::from(scene.map.proj_w),
        f64::from(scene.map.proj_h),
    );
    offers
}

/// Whether the photo is whole and of the readings' size.
fn fits_photo(photo: &Rgba, map: &Correspondence) -> bool {
    photo.is_consistent()
        && (photo.width, photo.height) == (map.cam_w, map.cam_h)
        && map.proj.len() == photo.width as usize * photo.height as usize
}

/// The surfaces of a scan worth mapping, the best first, or why there are none.
#[must_use]
pub fn in_scan(scene: &Scene<'_>, s: &FindSettings) -> Found {
    in_scan_with_planes(scene, s, None, None)
}

/// [`in_scan`], weighing each reading used to place an outline by its own error in `errors`
/// where it holds one (and falling back to its band bit for bit where it does not).
#[must_use]
pub fn in_scan_with_errors(scene: &Scene<'_>, s: &FindSettings, errors: Option<&Rgba>) -> Found {
    in_scan_with_planes(scene, s, errors, None)
}

/// [`in_scan_with_errors`], using reading-based [`Planes`] first when provided (with photo
/// colour shapes added afterwards where they do not duplicate a plane face).
#[must_use]
pub fn in_scan_with_planes(
    scene: &Scene<'_>,
    s: &FindSettings,
    errors: Option<&Rgba>,
    planes: Option<&Planes>,
) -> Found {
    let none = |why| Found {
        nothing: Some(why),
        ..Found::default()
    };
    if !fits_photo(scene.photo, scene.map) || scene.photo.data.is_empty() {
        return none(Nothing::NoPhoto);
    }
    if !scene.map.proj.iter().any(|p| p[0].is_finite()) {
        return none(Nothing::NoReadings);
    }
    let plane_list = planes
        .map(|p| planes_offers(p, scene, s))
        .unwrap_or_default();
    let (shapes, seen) = weigh::all_with_errors(scene, s, errors);
    if plane_list.is_empty() {
        if seen == 0 {
            return none(Nothing::NoShapes);
        }
        return worth::choose(&shapes, scene.map, s);
    }
    let mut offers = plane_list;
    let first = offers.len().min(6);
    if seen > 0 {
        let from_photo = worth::choose(&shapes, scene.map, s);
        for extra in from_photo.offers {
            if offers.len() >= s.max {
                break;
            }
            let dup = offers.iter().any(|p| {
                let limit = if extra.kind == SuggestionKind::Quad && p.kind == SuggestionKind::Quad
                {
                    WORTH_TABLE.quad_overlap
                } else {
                    0.65
                };
                outline::share(&extra.points, &p.points) > limit
            });
            if !dup {
                offers.push(extra);
            }
        }
    }
    names::give(
        &mut offers,
        f64::from(scene.map.proj_w),
        f64::from(scene.map.proj_h),
    );
    Found {
        offers,
        first,
        nothing: None,
    }
}

/// [`in_scan`] from the photo and the readings alone: where the light ends is worked out from
/// them.
#[must_use]
pub fn from_camera(photo: &Rgba, map: &Correspondence, s: &FindSettings) -> Vec<Suggestion> {
    from_camera_with_planes(photo, map, s, None, None)
}

/// [`from_camera`], weighing each reading used to place an outline by its own error in `errors`
/// where it holds one.
#[must_use]
pub fn from_camera_with_errors(
    photo: &Rgba,
    map: &Correspondence,
    s: &FindSettings,
    errors: Option<&Rgba>,
) -> Vec<Suggestion> {
    from_camera_with_planes(photo, map, s, errors, None)
}

/// [`from_camera_with_errors`], preferring reading-based [`Planes`] faces when provided.
#[must_use]
pub fn from_camera_with_planes(
    photo: &Rgba,
    map: &Correspondence,
    s: &FindSettings,
    errors: Option<&Rgba>,
    planes: Option<&Planes>,
) -> Vec<Suggestion> {
    if s.max == 0 || !fits_photo(photo, map) {
        return Vec::new();
    }
    let reach = Reach::of_scan(map, &map.invert());
    let scene = Scene {
        photo,
        black: None,
        map,
        reach: Some(&reach),
    };
    in_scan_with_planes(&scene, s, errors, planes).offers
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod planes_tests {
    use super::*;
    use crate::scan_bench::room::{Oddity, Rng};
    use crate::scan_bench::{Eye, Room, Thing};

    #[test]
    fn white_box_on_white_wall_is_found_with_planes_only() {
        let cam = (480u32, 270u32);
        let proj = (960u32, 540u32);
        let target = [0.0, 1.3, 0.0];
        let odd = Oddity {
            lean: 0.02,
            shift: [0.03, 0.0],
            ..Oddity::default()
        };
        let mut room = Room::new(
            [0.9; 3],
            Eye::new([-0.1, 1.35, 3.0], target, 2.4, proj, odd),
            Eye::new([0.45, 1.55, 3.0], target, 3.1, cam, Oddity::default()),
        );
        // Same white paint as the wall: zero colour contrast in photo.png.
        room.put(Thing::Box {
            at: [-0.45, 0.9],
            size: [0.55, 0.65, 0.45],
            turn: 0.55,
            paint: [0.9; 3],
        });
        let n = (cam.0 * cam.1) as usize;
        let mut rng = Rng::new(11);
        let mut map = Correspondence {
            cam_w: cam.0,
            cam_h: cam.1,
            proj_w: proj.0,
            proj_h: proj.1,
            proj: vec![[f32::NAN; 2]; n],
            confidence: vec![0; n],
            band: Vec::new(),
        };
        for i in 0..cam.0 * cam.1 {
            let c = Vec2::new(f64::from(i % cam.0) + 0.5, f64::from(i / cam.0) + 0.5);
            if let Some(p) = room.seen(c).and_then(|hit| room.lit(&hit)) {
                let p = p + Vec2::new(rng.bell(), rng.bell()) * 0.25;
                map.proj[i as usize] = [p.x as f32, p.y as f32];
                map.confidence[i as usize] = 255;
            }
        }
        let white_photo = Rgba::from_gray(&Gray::from_fn(cam.0, cam.1, |_, _| 220));
        let reach = Reach::of_scan(&map, &map.invert());
        let scene = Scene {
            photo: &white_photo,
            black: None,
            map: &map,
            reach: Some(&reach),
        };
        let settings = FindSettings::default();
        assert!(
            in_scan(&scene, &settings).offers.is_empty(),
            "photo-only finder cannot see a white box on a white wall"
        );
        let planes = Planes::find(&map, None, None).expect("planes found");
        let found = in_scan_with_planes(&scene, &settings, None, Some(&planes));
        assert!(found.nothing.is_none());
        assert!(
            found.offers.len() >= 2,
            "expected both visible white box faces, got {}: {:?}",
            found.offers.len(),
            found.offers.iter().map(|o| &o.label).collect::<Vec<_>>()
        );
        assert!(
            found
                .offers
                .iter()
                .all(|o| !o.label.to_ascii_lowercase().starts_with("plane ")),
            "labels must use plain names, never plane N: {:?}",
            found.offers.iter().map(|o| &o.label).collect::<Vec<_>>()
        );
        let via_cam = from_camera_with_planes(&white_photo, &map, &settings, None, Some(&planes));
        assert!(via_cam.len() >= 2);
    }
}
