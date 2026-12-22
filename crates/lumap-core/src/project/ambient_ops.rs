use super::ambient::{Piece, OWN_SOURCE};
use super::{is_valid_id, Crop, Fit, Issue, Mask, Project, Surface, Vec2, WarpKind};
use crate::ambient::Look;
use crate::warp::Quad;
use std::collections::HashSet;

impl Project {
    /// The pieces that can be drawn now: visible, not fully transparent, on a surface and
    /// with a source that both exist, on an output that is switched on.
    pub fn ambient_pieces(&self) -> Vec<(&Piece, &Surface)> {
        self.ambient_pieces_at(None)
    }

    /// [`Self::ambient_pieces`] at one hour of the day (0 to 24), or `None` for every piece
    /// whatever its hours.
    pub fn ambient_pieces_at(&self, hour: Option<f64>) -> Vec<(&Piece, &Surface)> {
        self.ambient_pieces_at_with_sun(hour, None)
    }

    /// Like [`Self::ambient_pieces_at`], resolving named day-part brackets against `today` when
    /// `self.ambient.sun_schedule` is [`crate::sun::SunSchedule::Solar`].
    pub fn ambient_pieces_at_with_sun(
        &self,
        hour: Option<f64>,
        today: Option<crate::sun::SunTimes>,
    ) -> Vec<(&Piece, &Surface)> {
        let parts = match (self.ambient.sun_schedule, today) {
            (crate::sun::SunSchedule::Solar, Some(sun)) => Some(crate::sun::day_parts_for_sun(sun)),
            _ => None,
        };
        self.ambient
            .pieces
            .iter()
            .filter(|p| p.visible && p.opacity > 0.0 && p.shows_at_with_sun(hour, parts.as_ref()))
            .filter_map(|p| Some((p, self.surface(&p.surface)?)))
            .filter(|(p, s)| {
                self.source(&p.source).is_some()
                    && self.output(&s.output).is_some_and(|o| o.enabled)
            })
            .collect()
    }

    /// True when the scene has a piece that some hour, or a press, can show: on a surface and
    /// with a source that both exist, on an output that is switched on. Such a scene has the
    /// room between shows, dark when it has nothing to draw just now; one without leaves the
    /// show as it is.
    #[must_use]
    pub fn ambient_has_pieces(&self) -> bool {
        self.ambient.pieces.iter().any(|p| {
            self.source(&p.source).is_some()
                && self
                    .surface(&p.surface)
                    .and_then(|s| self.output(&s.output))
                    .is_some_and(|o| o.enabled)
        })
    }

    /// True when the ambient scene would put light on the wall: there is something to draw
    /// and its level is above zero.
    pub fn ambient_drawable(&self) -> bool {
        self.ambient_drawable_at(None)
    }

    /// [`Self::ambient_drawable`] at one hour of the day.
    pub fn ambient_drawable_at(&self, hour: Option<f64>) -> bool {
        self.ambient_drawable_at_with_sun(hour, None)
    }

    /// [`Self::ambient_drawable_at`] resolving named day parts against `today`.
    pub fn ambient_drawable_at_with_sun(
        &self,
        hour: Option<f64>,
        today: Option<crate::sun::SunTimes>,
    ) -> bool {
        self.ambient.level > 0.0 && !self.ambient_pieces_at_with_sun(hour, today).is_empty()
    }

    /// The show as it is drawn with the ambient scene mixed in by `mix` (0 = the show alone,
    /// 1 = the ambient scene alone). The show's surfaces fade out by `1 - mix`; each piece is
    /// drawn as a copy of its surface with the piece's source, opacity and blend, above
    /// everything, faded in by `mix`; the master moves towards 1 by `mix`, because the ambient
    /// scene has its own level. Blackout is left as it is: it always wins.
    ///
    /// Cues, MIDI, the camera and the music are left out of the copy; it is only for drawing.
    #[must_use]
    pub fn with_ambient(&self, mix: f64) -> Self {
        self.with_ambient_at(mix, None)
    }

    /// [`Self::with_ambient`] with only the pieces shown at one hour of the day.
    #[must_use]
    pub fn with_ambient_at(&self, mix: f64, hour: Option<f64>) -> Self {
        self.with_ambient_at_with_sun(mix, hour, None)
    }

    /// [`Self::with_ambient_at`] resolving named day-part brackets against `today` when supplied.
    #[must_use]
    pub fn with_ambient_at_with_sun(
        &self,
        mix: f64,
        hour: Option<f64>,
        today: Option<crate::sun::SunTimes>,
    ) -> Self {
        self.with_ambient_present(
            mix,
            hour,
            today,
            &crate::presence::PresenceOutput::default(),
        )
    }

    /// The pieces drawn while room presence is `presence`: all of them, or only the clocks
    /// while it rests clock-only (when the scene has a clock; a scene without one rests as a
    /// dim glow of everything instead).
    #[must_use]
    pub fn ambient_pieces_present(
        &self,
        hour: Option<f64>,
        today: Option<crate::sun::SunTimes>,
        presence: &crate::presence::PresenceOutput,
    ) -> Vec<(&Piece, &Surface)> {
        let mut active = self.ambient_pieces_at_with_sun(hour, today);
        if presence.clock_only {
            let is_clock = |p: &Piece| {
                self.source(&p.source)
                    .is_some_and(|s| matches!(s.kind, super::SourceKind::Clock { .. }))
            };
            if active.iter().any(|(p, _)| is_clock(p)) {
                active.retain(|(p, _)| is_clock(p));
            }
        }
        active
    }

    /// [`Self::with_ambient_at_with_sun`] while room presence is `presence`: the pieces are
    /// drawn at its [`crate::presence::PresenceOutput::shown_level`] (dim while resting, black
    /// while dark, lifted by a greeting), and only the clocks stay while it rests clock-only.
    /// The show under it stays faded out by `mix`: an empty room goes dark, it does not get the
    /// show back.
    #[must_use]
    pub fn with_ambient_present(
        &self,
        mix: f64,
        hour: Option<f64>,
        today: Option<crate::sun::SunTimes>,
        presence: &crate::presence::PresenceOutput,
    ) -> Self {
        self.with_ambient_look(&Look::crossed(mix), hour, today, presence)
    }

    /// Returns `(from_hour, to_hour, t)` when `hour` is inside the day-part crossfade ramp
    /// just before a boundary where the active ambient pieces change.
    #[must_use]
    pub fn day_part_crossing(
        &self,
        hour: f64,
        today: Option<crate::sun::SunTimes>,
    ) -> Option<(f64, f64, f64)> {
        if self.ambient.part_cross_minutes <= 0.0
            || !self.ambient.follows_the_clock()
            || !hour.is_finite()
        {
            return None;
        }
        let cross_h = (self.ambient.part_cross_minutes / 60.0).clamp(0.0, 1.0);
        if cross_h <= 1e-6 {
            return None;
        }
        let parts = self.ambient.effective_day_parts(today);
        let h = hour.rem_euclid(24.0);
        for part in parts {
            let boundary = part.hours.until.rem_euclid(24.0);
            let dist = (boundary - h).rem_euclid(24.0);
            if dist > 1e-9 && dist < cross_h {
                let t = ((cross_h - dist) / cross_h).clamp(0.0, 1.0);
                let from_h = (boundary - cross_h - 0.01).rem_euclid(24.0);
                let to_h = (boundary + 0.01).rem_euclid(24.0);
                let same = self
                    .ambient_pieces_at_with_sun(Some(from_h), today)
                    .iter()
                    .map(|(p, _)| p.id.as_str())
                    .collect::<Vec<_>>()
                    == self
                        .ambient_pieces_at_with_sun(Some(to_h), today)
                        .iter()
                        .map(|(p, _)| p.id.as_str())
                        .collect::<Vec<_>>();
                if !same {
                    return Some((from_h, to_h, t));
                }
            }
        }
        None
    }

    /// The sources of the pieces drawn at `hour`. While one part of the day crosses into the next
    /// ([`Self::day_part_crossing`]) they are the pieces that go and the pieces that come, as
    /// [`Self::with_ambient_look`] draws them, so what they show moves for as long as it can be
    /// seen. A source two pieces show is there twice.
    #[must_use]
    pub fn ambient_sources_at(
        &self,
        hour: Option<f64>,
        today: Option<crate::sun::SunTimes>,
    ) -> Vec<&str> {
        let pieces = match hour.and_then(|h| self.day_part_crossing(h, today)) {
            Some((from_hour, to_hour, _)) => {
                let mut both = self.ambient_pieces_at_with_sun(Some(from_hour), today);
                both.extend(self.ambient_pieces_at_with_sun(Some(to_hour), today));
                both
            }
            None => self.ambient_pieces_at_with_sun(hour, today),
        };
        pieces
            .into_iter()
            .map(|(piece, _)| piece.source.as_str())
            .collect()
    }

    /// Two sets of ambient pieces (`from_hour` and `to_hour`) crossing by `cross` (`0..=1`).
    ///
    /// Pieces present in both hours stay steady at full weight `(1 - cross) + cross = 1`, while
    /// departing pieces scale by `1 - cross` and arriving pieces scale by `cross` so total light
    /// never jumps.
    #[must_use]
    pub fn with_ambient_crossing(
        &self,
        look: &Look,
        from_hour: Option<f64>,
        to_hour: Option<f64>,
        cross: f64,
        today: Option<crate::sun::SunTimes>,
        presence: &crate::presence::PresenceOutput,
    ) -> Self {
        let t = if cross.is_finite() {
            cross.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let from_active = self.ambient_pieces_present(from_hour, today, presence);
        let to_active = self.ambient_pieces_present(to_hour, today, presence);
        let mut weighted: Vec<(&Piece, &Surface, f64)> = Vec::new();
        for &(piece, surf) in &from_active {
            let in_both = to_active.iter().any(|(tp, _)| tp.id == piece.id);
            let w = if in_both { 1.0 } else { 1.0 - t };
            if w > 1e-6 {
                weighted.push((piece, surf, w));
            }
        }
        for &(piece, surf) in &to_active {
            if !from_active.iter().any(|(fp, _)| fp.id == piece.id) && t > 1e-6 {
                weighted.push((piece, surf, t));
            }
        }
        self.build_ambient_look_project(look, &weighted, presence)
    }

    /// The wall as `look` says: the show at `look.show`, the pieces drawn at `hour` faded in by
    /// `look.mix` and dimmed by `look.light`. Where neither is drawn the wall is black, so a
    /// scene with nothing for this hour, or at level 0, or saving energy is darker and never
    /// brings the last show back.
    #[must_use]
    pub fn with_ambient_look(
        &self,
        look: &Look,
        hour: Option<f64>,
        today: Option<crate::sun::SunTimes>,
        presence: &crate::presence::PresenceOutput,
    ) -> Self {
        if let Some(h) = hour {
            if let Some((from_h, to_h, t)) = self.day_part_crossing(h, today) {
                return self.with_ambient_crossing(
                    look,
                    Some(from_h),
                    Some(to_h),
                    t,
                    today,
                    presence,
                );
            }
        }
        let active = self.ambient_pieces_present(hour, today, presence);
        let weighted: Vec<(&Piece, &Surface, f64)> =
            active.into_iter().map(|(p, s)| (p, s, 1.0)).collect();
        self.build_ambient_look_project(look, &weighted, presence)
    }

    fn build_ambient_look_project(
        &self,
        look: &Look,
        weighted: &[(&Piece, &Surface, f64)],
        presence: &crate::presence::PresenceOutput,
    ) -> Self {
        let Look { mix, show, light } = look.clamped();
        let scale = presence.shown_level() * light;
        let mut surfaces: Vec<Surface> = self
            .surfaces
            .iter()
            .map(|s| Surface {
                opacity: s.opacity * show,
                ..s.clone()
            })
            .collect();
        let top = self.surfaces.iter().map(|s| s.z).max().unwrap_or(0);
        let mut next_z = top.saturating_add(1);
        let active_pairs: Vec<(&Piece, &Surface)> =
            weighted.iter().map(|&(p, s, _)| (p, s)).collect();
        for &(piece, on, weight) in weighted {
            // A piece with a zone is drawn on that part of its surface, with its whole picture.
            let on = &match piece.zone {
                Some(zone) => Surface {
                    warp: zone.warp(&on.warp),
                    masks: on.masks.iter().map(|m| zone.mask(m)).collect(),
                    crop: Crop::default(),
                    source_quad: None,
                    pins: Vec::new(),
                    fit: piece.fit,
                    ..on.clone()
                },
                // The surface's own fit is for its own picture.
                None => Surface {
                    fit: piece.fit,
                    ..on.clone()
                },
            };
            let mut masks = on.masks.clone();
            if piece.backdrop {
                masks.extend(backdrop_clear_masks(self, &active_pairs, piece, on));
            }
            let eff_opacity = (piece.opacity.clamp(0.0, 1.0) * mix * weight).clamp(0.0, 1.0);
            surfaces.push(Surface {
                id: format!("ambient-piece-{}", piece.id),
                source: piece.source.clone(),
                z: next_z,
                visible: true,
                opacity: eff_opacity,
                level: (on.level * self.ambient.level * scale).clamp(0.0, 1.0),
                blend_mode: piece.blend_mode,
                locked: true,
                masks: masks.clone(),
                ..on.clone()
            });
            next_z = next_z.saturating_add(1);
            for layer in &piece.layers {
                if !layer.visible || layer.opacity <= 0.0 || self.source(&layer.source).is_none() {
                    continue;
                }
                surfaces.push(Surface {
                    id: format!("ambient-piece-{}-layer-{}", piece.id, layer.id),
                    source: layer.source.clone(),
                    z: next_z,
                    visible: true,
                    opacity: (piece.opacity * layer.opacity * mix * weight).clamp(0.0, 1.0),
                    level: (on.level * self.ambient.level * scale).clamp(0.0, 1.0),
                    blend_mode: layer.blend_mode,
                    locked: true,
                    masks: masks.clone(),
                    fit: Fit::default(),
                    ..on.clone()
                });
                next_z = next_z.saturating_add(1);
            }
        }
        Self {
            schema_version: self.schema_version,
            name: self.name.clone(),
            blackout: self.blackout,
            master: self.master + (1.0 - self.master) * (1.0 - show),
            sources: self.sources.clone(),
            outputs: self.outputs.clone(),
            surfaces,
            ..Self::default()
        }
    }

    /// Where a piece is on its output: its surface's warp, or the part of it the piece's
    /// zone keeps to. `None` when its surface is gone.
    #[must_use]
    pub fn ambient_piece_warp(&self, piece: &Piece) -> Option<WarpKind> {
        let on = self.surface(&piece.surface)?;
        Some(piece_warp(piece, on))
    }

    /// The ambient piece drawn at point `at` of output `output` (0 to 1), the topmost where
    /// several are: a piece is clicked, not the show's surface under it. A piece drawn in a
    /// zone answers only inside its zone; a hidden piece only when no shown piece is there.
    #[must_use]
    pub fn ambient_piece_at(&self, output: &str, at: Vec2) -> Option<&Piece> {
        let covers = |piece: &Piece| {
            let Some(on) = self.surface(&piece.surface).filter(|s| s.output == output) else {
                return false;
            };
            crate::ambient::zones::uv_inside(&piece_warp(piece, on), at).is_some()
        };
        let mut under = self.ambient.pieces.iter().rev().filter(|p| covers(p));
        let first = under.next()?;
        if first.visible {
            return Some(first);
        }
        under.find(|p| p.visible).or(Some(first))
    }

    /// The topmost visible surface on output `output` at point `at` (0 to 1), and where on it
    /// (its own 0 to 1), for something dropped there.
    #[must_use]
    pub fn surface_at(&self, output: &str, at: Vec2) -> Option<(&Surface, Vec2)> {
        let mut on: Vec<&Surface> = self
            .surfaces
            .iter()
            .filter(|s| s.output == output && s.visible)
            .collect();
        // Drawn in z order, later ones over earlier: the last one there is on top.
        on.sort_by_key(|s| s.z);
        on.into_iter()
            .rev()
            .find_map(|s| crate::ambient::zones::uv_inside(&s.warp, at).map(|uv| (s, uv)))
    }

    /// Takes out the pieces whose surface or source is gone, and the sources made for a piece
    /// (ids starting [`OWN_SOURCE`]) that nothing shows any more. Call it in the same edit that
    /// deletes a surface or replaces a piece, so nothing is left dangling. Returns how many
    /// pieces and sources went.
    pub fn tidy_ambient(&mut self) -> usize {
        let before = self.ambient.pieces.len() + self.sources.len();
        let surfaces: HashSet<&str> = self.surfaces.iter().map(|s| s.id.as_str()).collect();
        let sources: HashSet<&str> = self.sources.iter().map(|s| s.id.as_str()).collect();
        let keep: Vec<bool> = self
            .ambient
            .pieces
            .iter()
            .map(|p| surfaces.contains(p.surface.as_str()) && sources.contains(p.source.as_str()))
            .collect();
        let mut keep = keep.into_iter();
        self.ambient.pieces.retain(|_| keep.next().unwrap_or(true));
        for p in &mut self.ambient.pieces {
            p.layers.retain(|l| sources.contains(l.source.as_str()));
        }
        let used: HashSet<String> = self
            .surfaces
            .iter()
            .map(|s| s.source.clone())
            .chain(self.ambient.pieces.iter().flat_map(|p| {
                std::iter::once(p.source.clone()).chain(p.layers.iter().map(|l| l.source.clone()))
            }))
            .collect();
        self.sources
            .retain(|s| !s.id.starts_with(OWN_SOURCE) || used.contains(&s.id));
        before - self.ambient.pieces.len() - self.sources.len()
    }

    /// True when a piece shows this source.
    pub fn ambient_uses_source(&self, id: &str) -> bool {
        self.ambient
            .pieces
            .iter()
            .any(|p| p.source == id || p.layers.iter().any(|l| l.source == id))
    }

    /// Ambient findings. A piece whose surface or source is gone is only a warning: it is
    /// skipped when drawing, and a show must never be refused because of its ambient scene.
    pub(super) fn validate_ambient(&self, issues: &mut Vec<Issue>) {
        let a = &self.ambient;
        let mut seen = HashSet::new();
        for p in &a.pieces {
            if !is_valid_id(&p.id) {
                issues.push(Issue::err(format!(
                    "ambient piece id {:?} must match [A-Za-z0-9_-]+",
                    p.id
                )));
            }
            if !seen.insert(p.id.as_str()) {
                issues.push(Issue::err(format!("duplicate ambient piece id {:?}", p.id)));
            }
            if self.surface(&p.surface).is_none() {
                issues.push(Issue::warn(format!(
                    "ambient piece {:?} sits on unknown surface {:?} and is not shown",
                    p.id, p.surface
                )));
            }
            if self.source(&p.source).is_none() {
                issues.push(Issue::warn(format!(
                    "ambient piece {:?} shows unknown source {:?} and is not shown",
                    p.id, p.source
                )));
            }
            if !p.opacity.is_finite() {
                issues.push(Issue::err(format!(
                    "ambient piece {:?} opacity is not a finite number",
                    p.id
                )));
            }
            let mut layer_ids = HashSet::new();
            for layer in &p.layers {
                if !is_valid_id(&layer.id) {
                    issues.push(Issue::err(format!(
                        "ambient piece {:?} layer id {:?} must match [A-Za-z0-9_-]+",
                        p.id, layer.id
                    )));
                }
                if !layer_ids.insert(layer.id.as_str()) {
                    issues.push(Issue::err(format!(
                        "duplicate layer id {:?} in ambient piece {:?}",
                        layer.id, p.id
                    )));
                }
                if !layer.opacity.is_finite() {
                    issues.push(Issue::err(format!(
                        "ambient piece {:?} layer {:?} opacity is not a finite number",
                        p.id, layer.id
                    )));
                }
                if self.source(&layer.source).is_none() {
                    issues.push(Issue::warn(format!(
                        "ambient piece {:?} layer {:?} shows unknown source {:?} and is not shown",
                        p.id, layer.id, layer.source
                    )));
                }
            }
        }
        for (name, v) in [
            ("after_seconds", a.after_seconds),
            ("fade_seconds", a.fade_seconds),
            ("part_cross_minutes", a.part_cross_minutes),
            ("level", a.level),
        ] {
            if !v.is_finite() || v < 0.0 {
                issues.push(Issue::err(format!(
                    "ambient {name} must be a finite number, zero or more"
                )));
            }
        }
        if a.enabled && !self.ambient_drawable() {
            issues.push(Issue::warn(if self.ambient_has_pieces() {
                "the ambient scene is switched on but has nothing it can show: the wall is dark between shows"
            } else {
                "the ambient scene is switched on but has nothing it can show"
            }));
        }
    }
}

/// Feathered margin subtracted around every text-bearing piece's footprint when drawing a
/// backdrop piece, so overlays, banners, and clocks stay readable regardless of piece order.
const BACKDROP_CLEAR_PAD: f64 = 0.025;
const BACKDROP_CLEAR_FEATHER: f64 = 0.03;

/// A piece's own warp on its surface.
fn piece_warp(piece: &Piece, on: &Surface) -> WarpKind {
    piece
        .zone
        .map_or_else(|| on.warp.clone(), |zone| zone.warp(&on.warp))
}

fn warp_outer_quad(warp: &WarpKind) -> Quad {
    match warp {
        WarpKind::Quad(q) => *q,
        WarpKind::Bezier(m) => m.outer_quad(),
    }
}

fn backdrop_clear_masks(
    project: &Project,
    active: &[(&Piece, &Surface)],
    bg_piece: &Piece,
    bg_surface: &Surface,
) -> Vec<Mask> {
    let Ok(bg_h) = warp_outer_quad(&bg_surface.warp).homography() else {
        return Vec::new();
    };
    let mut masks = Vec::new();
    for &(other_piece, other_surface) in active {
        if other_piece.id == bg_piece.id || other_surface.output != bg_surface.output {
            continue;
        }
        let is_text = project
            .source(&other_piece.source)
            .is_some_and(|s| s.kind.is_text_bearing());
        if !is_text {
            continue;
        }
        let corners = warp_outer_quad(&piece_warp(other_piece, other_surface)).corners;
        let mut u = [Vec2::ZERO; 4];
        let mut ok = true;
        for (idx, c) in corners.into_iter().enumerate() {
            match bg_h.unmap(c) {
                Some(mapped) if mapped.is_finite() => u[idx] = mapped,
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            continue;
        }
        let hx = ((u[1] - u[0]) + (u[2] - u[3])).scale(0.5);
        let ux = if hx.length() > 1e-9 {
            hx.scale(1.0 / hx.length())
        } else {
            Vec2::new(1.0, 0.0)
        };
        let vy = ((u[3] - u[0]) + (u[2] - u[1])).scale(0.5);
        let uy = if vy.length() > 1e-9 {
            vy.scale(1.0 / vy.length())
        } else {
            Vec2::new(0.0, 1.0)
        };
        let pad_x = ux.scale(BACKDROP_CLEAR_PAD);
        let pad_y = uy.scale(BACKDROP_CLEAR_PAD);
        let points = vec![
            u[0] - pad_x - pad_y,
            u[1] + pad_x - pad_y,
            u[2] + pad_x + pad_y,
            u[3] - pad_x + pad_y,
        ];
        let lo = -BACKDROP_CLEAR_FEATHER;
        let hi = 1.0 + BACKDROP_CLEAR_FEATHER;
        let all_left = points.iter().all(|p| p.x < lo);
        let all_right = points.iter().all(|p| p.x > hi);
        let all_above = points.iter().all(|p| p.y < lo);
        let all_below = points.iter().all(|p| p.y > hi);
        if all_left || all_right || all_above || all_below {
            continue;
        }
        masks.push(Mask {
            points,
            feather: BACKDROP_CLEAR_FEATHER,
            subtract: true,
        });
    }
    masks
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod crossing_tests {
    use super::*;
    use crate::ambient::Look;
    use crate::presence::PresenceOutput;
    use crate::project::{day_part, demo_project};

    #[test]
    fn halfway_through_day_part_change_both_scenes_are_at_half_and_total_light_never_jumps() {
        let mut p = demo_project();
        let surf = p.surfaces[0].id.clone();
        let src = p.sources[0].id.clone();
        let mut dusk = Piece::new("dusk-look", &surf, &src);
        dusk.hours = Some(day_part("dusk").unwrap().hours);
        let mut eve = Piece::new("eve-look", &surf, &src);
        eve.hours = Some(day_part("evening").unwrap().hours);
        let all_day = Piece::new("all-day", &surf, &src);
        p.ambient.pieces = vec![dusk, eve, all_day];
        p.ambient.part_cross_minutes = 5.0;

        // Dusk ends at 20:00; 5 min ramp is 19:55..20:00; halfway is 19:57:30 (19 + 57.5/60).
        let mid_hour = 19.0 + 57.5 / 60.0;
        let out = p.with_ambient_look(
            &Look::SCENE,
            Some(mid_hour),
            None,
            &PresenceOutput::default(),
        );
        let op = |id: &str| {
            out.surfaces
                .iter()
                .find(|s| s.id == format!("ambient-piece-{id}"))
                .map_or(0.0, |s| s.opacity)
        };
        let d = op("dusk-look");
        let e = op("eve-look");
        let a = op("all-day");
        assert!((d - 0.5).abs() < 1e-6, "dusk opacity = {d}");
        assert!((e - 0.5).abs() < 1e-6, "evening opacity = {e}");
        assert!((d + e - 1.0).abs() < 1e-6, "total light steady: {}", d + e);
        assert!((a - 1.0).abs() < 1e-6, "all-day piece stays steady: {a}");

        // Across the whole ramp, total dusk+evening light stays 1.0 without jumping.
        for step in 1..10 {
            let h = 19.0 + (55.0 + f64::from(step) * 0.5) / 60.0;
            let frame =
                p.with_ambient_look(&Look::SCENE, Some(h), None, &PresenceOutput::default());
            let total: f64 = ["dusk-look", "eve-look"]
                .iter()
                .filter_map(|id| {
                    frame
                        .surfaces
                        .iter()
                        .find(|s| s.id == format!("ambient-piece-{id}"))
                        .map(|s| s.opacity)
                })
                .sum();
            assert!((total - 1.0).abs() < 1e-6, "at {h}: {total}");
        }
    }

    #[test]
    fn what_the_coming_part_of_the_day_shows_is_wanted_from_the_start_of_the_crossfade() {
        let mut p = demo_project();
        let surf = p.surfaces[0].id.clone();
        let mut dusk = Piece::new("dusk-look", &surf, "grid");
        dusk.hours = Some(day_part("dusk").unwrap().hours);
        let mut eve = Piece::new("eve-look", &surf, "bars");
        eve.hours = Some(day_part("evening").unwrap().hours);
        p.ambient.pieces = vec![dusk, eve];
        p.ambient.part_cross_minutes = 6.0;

        // Dusk ends at 20:00, so the two cross from 19:54.
        assert!(p.ambient_sources_at(Some(12.0), None).is_empty());
        assert_eq!(p.ambient_sources_at(Some(19.5), None), ["grid"]);
        assert_eq!(p.ambient_sources_at(Some(19.95), None), ["grid", "bars"]);
        assert_eq!(p.ambient_sources_at(Some(20.0), None), ["bars"]);
        // At 0 minutes they swap at once, and nothing is drawn before its hour.
        p.ambient.part_cross_minutes = 0.0;
        assert_eq!(p.ambient_sources_at(Some(19.95), None), ["grid"]);
    }

    #[test]
    fn every_piece_a_crossfade_draws_has_its_source_wanted() {
        let mut p = demo_project();
        let surf = p.surfaces[0].id.clone();
        // Its own hours end inside the crossfade, and it is drawn until the crossfade is over.
        let mut late = Piece::new("late-look", &surf, "grid");
        late.hours = Some(crate::project::Hours {
            from: 18.0,
            until: 19.95,
        });
        let mut eve = Piece::new("eve-look", &surf, "bars");
        eve.hours = Some(day_part("evening").unwrap().hours);
        p.ambient.pieces = vec![late, eve];
        p.ambient.part_cross_minutes = 6.0;
        for minute in 50..62 {
            let hour = Some(19.0 + f64::from(minute) / 60.0);
            let wall = p.with_ambient_look(&Look::SCENE, hour, None, &PresenceOutput::default());
            let drawn: Vec<&str> = wall
                .surfaces
                .iter()
                .filter(|s| s.id.starts_with("ambient-piece-"))
                .map(|s| s.source.as_str())
                .collect();
            assert_eq!(p.ambient_sources_at(hour, None), drawn, "19:{minute}");
        }
    }
}
