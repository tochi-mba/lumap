//! One surface followed through the finder: what each step still has of it. Only public calls of
//! `lumap_vision` are used, with the finder's own limits, so a changed finder is measured too.

use super::shape::{inside, share};
use lumap_core::geom::Vec2;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::facets::{self, Facet, FacetSettings};
use lumap_vision::features;
use lumap_vision::find::{self, FindSettings, Suggestion};
use lumap_vision::{Gray, Rgba};
use std::fmt;

/// The columns of [`Row`].
pub const HEAD: &str =
    "                                    size%  read%  colour  (read%)  edges  photo  \
                        +reads  first36  carried  offered   lost at";
/// A step has a surface when what it holds shares this much with it.
const HAS: f64 = 0.5;

/// What the finder's steps make of one photo.
pub struct Made<'a> {
    corr: &'a Correspondence,
    colour: Vec<Facet>,
    edges: Vec<Vec<Vec2>>,
    photo: Vec<Suggestion>,
    read: Vec<Suggestion>,
    first: Vec<Suggestion>,
    carried: Vec<Suggestion>,
}

/// The best each step has of one surface, 0 to 1.
pub struct Row {
    /// Its size in the camera's picture, in per cent.
    pub size: f64,
    /// The share of its camera pixels with a reading, in per cent.
    pub read: f64,
    /// One patch of one colour, and the share of that patch that was read.
    pub colour: (f64, f64),
    /// One closed line of edge pixels.
    pub edges: f64,
    /// All the photo gives, whatever was read.
    pub photo: f64,
    /// Those with enough readings.
    pub with_reads: f64,
    /// The first 36 of them.
    pub first: f64,
    /// Carried to the projector, however many.
    pub carried: f64,
    /// Offered.
    pub offered: f64,
}

impl<'a> Made<'a> {
    pub fn new(color: &Rgba, corr: &'a Correspondence) -> Self {
        let normal = FindSettings::default();
        let many = FindSettings {
            max: 5000,
            ..normal
        };
        let least = f64::from(color.width) * f64::from(color.height) * normal.min_area_fraction;
        let grey = Gray::from_rgba(color);
        let edges = features::canny(&features::blur(&grey, 1.0), 25.0, 65.0);
        let settings = FacetSettings {
            min_area: least,
            ..FacetSettings::default()
        };
        Self {
            corr,
            colour: facets::segment(color, Some(&corr.proj), &settings),
            edges: features::contours(&edges)
                .into_iter()
                .filter(|c| features::polygon_area(c) >= least)
                .collect(),
            photo: find::find_surfaces(color, None, &many),
            read: find::find_surfaces(color, Some(&corr.proj), &many),
            first: find::find_surfaces(
                color,
                Some(&corr.proj),
                &FindSettings {
                    max: normal.max * 3,
                    ..normal
                },
            ),
            carried: find::from_camera(color, corr, &many),
        }
    }

    /// The largest outlines both ways of looking give, and how many corners each has: more than
    /// twelve that are no quad are thrown away without a word.
    pub fn say(&self) {
        let picture = self.corr.proj.len().max(1) as f64;
        let colour: Vec<(&[Vec2], f64)> = self
            .colour
            .iter()
            .map(|f| (f.outline.as_slice(), 100.0 * f.seen))
            .collect();
        let edges: Vec<(&[Vec2], f64)> = self.edges.iter().map(|e| (&e[..], -1.0)).collect();
        for (name, list) in [("colour patches", colour), ("closed edges", edges)] {
            let corners = |o: &[Vec2]| features::simplify(o, 2.0, true).len();
            let many = list.iter().filter(|(o, _)| corners(o) > 12).count();
            println!(
                "\n{name} over the least size: {}, of which {many} have more than 12 corners",
                list.len()
            );
            for (o, seen) in list.iter().take(14) {
                println!(
                    "  {:5.2} % of the picture, {:>3} corners{}",
                    100.0 * features::polygon_area(o) / picture,
                    corners(o),
                    if *seen < 0.0 {
                        String::new()
                    } else {
                        format!(", {seen:.0} % read")
                    }
                );
            }
        }
        println!(
            "shapes the photo gives {}, with readings {}, first {}, carried {}",
            self.photo.len(),
            self.read.len(),
            self.first.len(),
            self.carried.len()
        );
    }

    pub fn follow(&self, camera: &[Vec2; 4], projector: &[Vec2], offered: &[Suggestion]) -> Row {
        let of = |list: &[Suggestion], key: &[Vec2]| {
            list.iter()
                .map(|s| share(key, &s.points))
                .fold(0.0, f64::max)
        };
        let (mut size, mut read) = (0usize, 0usize);
        for y in 0..self.corr.cam_h {
            for x in 0..self.corr.cam_w {
                if inside(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5), camera) {
                    size += 1;
                    read += usize::from(self.corr.get(x, y).is_some());
                }
            }
        }
        let colour = self
            .colour
            .iter()
            .map(|f| (share(camera, &f.outline), 100.0 * f.seen))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((0.0, 0.0));
        Row {
            size: 100.0 * size as f64 / self.corr.proj.len().max(1) as f64,
            read: 100.0 * read as f64 / size.max(1) as f64,
            colour,
            edges: self
                .edges
                .iter()
                .map(|e| share(camera, e))
                .fold(0.0, f64::max),
            photo: of(&self.photo, camera),
            with_reads: of(&self.read, camera),
            first: of(&self.first, camera),
            carried: of(&self.carried, projector),
            offered: of(offered, projector),
        }
    }
}

impl Row {
    /// The step that lost it.
    pub fn lost(&self) -> &'static str {
        if self.offered >= HAS {
            "(offered)"
        } else if self.photo < HAS && self.colour.0.max(self.edges) < HAS {
            "never one shape in the photo"
        } else if self.photo < HAS {
            "its shape was refused"
        } else if self.with_reads < HAS {
            "too few readings"
        } else if self.first < HAS {
            "not in the first 36"
        } else if self.carried < HAS {
            "carried wrongly to the projector"
        } else {
            "not in the first 12"
        }
    }
}

impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:6.2} {:6.0} {:7.2} {:8.0} {:6.2} {:6.2} {:7.2} {:8.2} {:8.2} {:8.2}   {}",
            self.size,
            self.read,
            self.colour.0,
            self.colour.1,
            self.edges,
            self.photo,
            self.with_reads,
            self.first,
            self.carried,
            self.offered,
            self.lost()
        )
    }
}
