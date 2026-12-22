//! What each surface of the show is good for, with what the scans measured of it: the cards the
//! core casts parts from ([`lumap_core::autoshow::cast_surfaces`]).

use super::Editor;
use crate::scan::surface::{seen, TEXT_PX};
use crate::scan::{text_bands, ScanData};
use lumap_core::autoshow::{cast_surfaces, surface_cards, SurfaceCard, SurfacePart};
use lumap_core::geom::Vec2;
use lumap_core::project::Surface;
use lumap_vision::room_features::FeatureKind;
use std::collections::BTreeMap;

/// Points a surface is looked at on for clutter, across and down.
const GRID: u32 = 16;

impl Editor {
    /// A card for each surface that is not a made show's: what the show file says of it, and what
    /// its projector's scan measured. A few milliseconds a surface with a scan: for when a show
    /// or a scene is made, not for every frame.
    #[must_use]
    pub fn surface_cards(&self) -> Vec<SurfaceCard> {
        let mut cards = surface_cards(&self.project);
        for card in &mut cards {
            let Some(surface) = self.project.surface(&card.id) else {
                continue;
            };
            if let Some(scan) = self.scans.get(&surface.output) {
                measure(card, &scan, surface);
            }
        }
        cards
    }

    /// The part each surface plays, by its id, from [`Editor::surface_cards`].
    #[must_use]
    pub fn surface_parts(&self) -> BTreeMap<String, SurfacePart> {
        cast_surfaces(&self.surface_cards())
    }
}

/// Fills `card` with what `scan` measured of `surface`.
fn measure(card: &mut SurfaceCard, scan: &ScanData, surface: &Surface) {
    let (w, h) = (f64::from(scan.map.proj_w), f64::from(scan.map.proj_h));
    if w == 0.0 || h == 0.0 {
        return;
    }
    let corners = surface.warp.outer_corners();
    let face = text_bands::measure_face(scan, &corners.map(|c| Vec2::new(c.x * w, c.y * h)));
    card.flat = face.flat;
    card.sharp = face.sharp;
    card.gives_back = seen(scan, surface)
        .and_then(|s| s.lift)
        .map(|lift| f64::from(lift) / 255.0);
    // Too little of it read to know its plane is not the same as no room for words.
    card.reads = face
        .flat
        .map(|_| text_bands::on_surface(scan, surface, TEXT_PX).is_some());
    card.ledges = scan
        .features
        .iter()
        .filter(|f| f.sure && matches!(f.kind, FeatureKind::Ledge | FeatureKind::Lip))
        .filter(|f| {
            surface
                .warp
                .output_to_uv(f.middle())
                .is_some_and(|p| (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y))
        })
        .count();
    let at = |i: u32| (f64::from(i) + 0.5) / f64::from(GRID);
    let messy = (0..GRID * GRID)
        .map(|i| {
            surface
                .warp
                .uv_to_output(Vec2::new(at(i % GRID), at(i / GRID)))
        })
        .filter(|p| scan.features.iter().any(|f| f.keep_dark && f.covers(*p)))
        .count();
    card.clutter = messy as f64 / f64::from(GRID * GRID);
}

#[cfg(test)]
#[path = "surface_parts_tests.rs"]
mod tests;
