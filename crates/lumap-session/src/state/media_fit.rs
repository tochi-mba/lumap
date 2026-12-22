//! How a surface's picture sits on it, set by hand: the choice, the point Fill keeps in view,
//! and one choice for every photo in the show.

use super::{Editor, Geometry, GeometryKind, SetGeometry};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{Fit, SourceKind, Surface};

/// True for what a camera or a phone took and lumap plays back: photos, films,
/// sequences, and those that take turns.
#[must_use]
pub fn is_photo_or_film(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Image { .. }
            | SourceKind::Video { .. }
            | SourceKind::Sequence { .. }
            | SourceKind::Turns(_)
    )
}

impl Editor {
    /// Changes how a surface's picture sits on it. A drag of the point is one undo step until
    /// [`Editor::commit`]. Refused during a show, like every edit; a cue or a controller may
    /// still move `/surface/<id>/fit`.
    pub fn set_fit(&mut self, surface: &str, fit: Fit) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(before) = self.project.surface(surface).map(|s| s.fit) else {
            return false;
        };
        if before == fit {
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Picture shape of {surface}"),
            Box::new(SetGeometry {
                surface: surface.into(),
                what: GeometryKind::Fit,
                before: Geometry::Fit(before),
                after: Geometry::Fit(fit),
            }),
        );
        self.tell_fit(surface, before, fit);
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// The other surfaces with a photo or a film that "Fit all photos like this" may change:
    /// unlocked, and with a picture of their own and no share of one laid across several.
    pub fn other_photos<'a>(&'a self, surface: &'a str) -> impl Iterator<Item = &'a Surface> {
        self.project
            .surfaces
            .iter()
            .filter(move |s| s.id != surface && s.source_quad.is_none() && !s.locked)
            .filter(|s| {
                self.project
                    .source(&s.source)
                    .is_some_and(|src| is_photo_or_film(&src.kind))
            })
    }

    /// Those of [`Editor::other_photos`] whose choice is not the one `surface` has.
    #[must_use]
    pub fn photos_fitted_otherwise(&self, surface: &str) -> Vec<String> {
        let Some(like) = self.project.surface(surface).map(|s| s.fit) else {
            return Vec::new();
        };
        self.other_photos(surface)
            .filter(|s| (s.fit.mode, s.fit.toward_next) != (like.mode, like.toward_next))
            .map(|s| s.id.clone())
            .collect()
    }

    /// Gives every one of [`Editor::other_photos`] the choice `surface` has, as one undo
    /// step, and says how many changed. Each keeps its own point, because where a face is
    /// belongs to its photo.
    pub fn fit_photos_like(&mut self, surface: &str) -> usize {
        let others = self.photos_fitted_otherwise(surface);
        let Some(like) = self.project.surface(surface).map(|s| s.fit) else {
            return 0;
        };
        if others.is_empty() {
            return 0;
        }
        let before: Vec<(String, Fit)> = self
            .project
            .surfaces
            .iter()
            .filter(|s| others.contains(&s.id))
            .map(|s| (s.id.clone(), s.fit))
            .collect();
        let done = self.edit_named(format!("Fit all photos like {surface}"), |p| {
            for s in p.surfaces.iter_mut().filter(|s| others.contains(&s.id)) {
                s.fit = Fit {
                    focus: s.fit.focus,
                    chosen: true,
                    ..like
                };
            }
        });
        if !done {
            return 0;
        }
        for (id, was) in &before {
            let now = Fit {
                focus: was.focus,
                ..like
            };
            self.tell_fit(id, *was, now);
        }
        before.len()
    }

    /// Sends what changed to the controllers that follow lumap.
    fn tell_fit(&self, surface: &str, before: Fit, now: Fit) {
        let Some(feedback) = &self.feedback else {
            return;
        };
        for (part, was, is) in [
            ("fit", before.number(), now.number()),
            ("focus/x", before.focus.x, now.focus.x),
            ("focus/y", before.focus.y, now.focus.y),
        ] {
            let address = ParamAddress::parse(&format!("/surface/{surface}/{part}"));
            if let (true, Ok(address)) = ((was - is).abs() > f64::EPSILON, address) {
                feedback.send(&ParamPatch {
                    address,
                    value: ParamValue::Number(is),
                });
            }
        }
    }
}

#[cfg(test)]
#[path = "media_fit_tests.rs"]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;
