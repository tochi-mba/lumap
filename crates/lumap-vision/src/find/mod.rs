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

use crate::correspondence::Correspondence;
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
            max: 12,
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
    if fits_photo(scene.photo, scene.map) {
        weigh::all(scene, s).0
    } else {
        Vec::new()
    }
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
    let (shapes, seen) = weigh::all(scene, s);
    if seen == 0 {
        return none(Nothing::NoShapes);
    }
    worth::choose(&shapes, scene.map, s)
}

/// [`in_scan`] from the photo and the readings alone: where the light ends is worked out from
/// them.
#[must_use]
pub fn from_camera(photo: &Rgba, map: &Correspondence, s: &FindSettings) -> Vec<Suggestion> {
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
    in_scan(&scene, s).offers
}
