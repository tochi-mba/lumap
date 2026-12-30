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

    /// Returns `(from_hour, to_hour, t)` when `hour` is inside the crossfade that leads up to
    /// the next change of the pieces shown: `from_hour` is where that crossfade starts (the
    /// pieces that are up now, all of them in full), `to_hour` the hour of the change, and `t`
    /// how far along it is.
    ///
    /// The changes are where the pieces' own hours start and end, named parts or not. The
    /// crossfade is never longer than the time since the change before it, so two changes close
    /// together never overlap and each starts from what is really on the wall.
    #[must_use]
    pub fn day_part_crossing(
        &self,
        hour: f64,
        today: Option<crate::sun::SunTimes>,
    ) -> Option<(f64, f64, f64)> {
        let cross_h = (self.ambient.part_cross_minutes / 60.0).clamp(0.0, 1.0);
        if cross_h.is_nan() || cross_h <= 1e-6 || !hour.is_finite() {
            return None;
        }
        let h = hour.rem_euclid(24.0);
        let solar = match (self.ambient.sun_schedule, today) {
            (crate::sun::SunSchedule::Solar, Some(sun)) => Some(crate::sun::day_parts_for_sun(sun)),
            _ => None,
        };
        let shown = |at: f64| -> Vec<&str> {
            self.ambient_pieces_at_with_sun(Some(at.rem_euclid(24.0)), today)
                .into_iter()
                .map(|(p, _)| p.id.as_str())
                .collect()
        };
        let edges: Vec<f64> = self
            .ambient
            .pieces
            .iter()
            .flat_map(Piece::spans)
            .map(|hours| crate::sun::resolve_hours(hours, solar.as_ref()))
            .flat_map(|hours| [hours.from, hours.until])
            .filter(|e| e.is_finite())
            .map(|e| e.rem_euclid(24.0))
            .collect();
        // The nearest of `edges` by `away`, within the crossfade, where the pieces really change
        // (one piece may end where another stretch of its own begins).
        let nearest = |away: &dyn Fn(f64) -> f64, changes: &dyn Fn(f64) -> bool| {
            let mut near: Vec<(f64, f64)> = edges
                .iter()
                .map(|&e| (away(e), e))
                .filter(|&(d, _)| d < cross_h)
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            near.into_iter().find(|&(_, e)| changes(e))
        };
        let now = shown(h);
        let (ahead, to_hour) = nearest(&|e| (e - h).rem_euclid(24.0), &|e| shown(e) != now)?;
        // Just before an edge: a few milliseconds, less than any frame.
        let before = nearest(&|e| (h - e).rem_euclid(24.0), &|e| shown(e - 1e-6) != now);
        let (length, from_hour) = match before {
            Some((behind, e)) if ahead + behind < cross_h => (ahead + behind, e),
            _ => (cross_h, (to_hour - cross_h).rem_euclid(24.0)),
        };
        let t = (1.0 - ahead / length).clamp(0.0, 1.0);
        Some((from_hour, to_hour, t))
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
        // In the scene's own order, so what lies over what is the same before, during and after:
        // a clock shown all day stays in front of the picture that comes in behind it.
        let mut weighted: Vec<(&Piece, &Surface, f64)> = Vec::new();
        for piece in &self.ambient.pieces {
            let leaving = from_active.iter().find(|(p, _)| p.id == piece.id);
            let arriving = to_active.iter().find(|(p, _)| p.id == piece.id);
            let (surf, weight) = match (leaving, arriving) {
                (Some(&(_, surf)), Some(_)) => (surf, 1.0),
                (Some(&(_, surf)), None) => (surf, 1.0 - t),
                (None, Some(&(_, surf))) => (surf, t),
                (None, None) => continue,
            };
            if weight > 1e-6 {
                weighted.push((piece, surf, weight));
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
            let piece_source_quad = room_aligned_source_quad(self, &piece.source, piece, on);
            surfaces.push(Surface {
                id: format!("ambient-piece-{}", piece.id),
                source: piece.source.clone(),
                z: next_z,
                visible: true,
                opacity: eff_opacity,
                level: (on.level * self.ambient.level * scale).clamp(0.0, 1.0),
                blend_mode: piece.blend_mode,
                locked: true,
                source_quad: piece_source_quad,
                masks: masks.clone(),
                ..on.clone()
            });
            next_z = next_z.saturating_add(1);
            for layer in &piece.layers {
                if !layer.visible || layer.opacity <= 0.0 || self.source(&layer.source).is_none() {
                    continue;
                }
                let layer_source_quad = room_aligned_source_quad(self, &layer.source, piece, on);
                surfaces.push(Surface {
                    id: format!("ambient-piece-{}-layer-{}", piece.id, layer.id),
                    source: layer.source.clone(),
                    z: next_z,
                    visible: true,
                    opacity: (piece.opacity * layer.opacity * mix * weight).clamp(0.0, 1.0),
                    level: (on.level * self.ambient.level * scale).clamp(0.0, 1.0),
                    blend_mode: layer.blend_mode,
                    locked: true,
                    source_quad: layer_source_quad,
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

fn is_full_frame_warp(warp: &WarpKind) -> bool {
    let c = warp.outer_corners();
    let eq = |p: Vec2, x: f64, y: f64| (p.x - x).abs() < 1e-4 && (p.y - y).abs() < 1e-4;
    eq(c[0], 0.0, 0.0) && eq(c[1], 1.0, 0.0) && eq(c[2], 1.0, 1.0) && eq(c[3], 0.0, 1.0)
}

/// Keeps `SourceKind::Room` pieces/layers aligned to real room geometry when drawn on a
/// sub-frame surface without a zone or explicit `source_quad`.
fn room_aligned_source_quad(
    project: &Project,
    source_id: &str,
    piece: &Piece,
    on: &Surface,
) -> Option<[Vec2; 4]> {
    if piece.zone.is_some() || on.source_quad.is_some() || is_full_frame_warp(&on.warp) {
        return on.source_quad;
    }
    let is_room = project
        .source(source_id)
        .is_some_and(|s| matches!(s.kind, super::SourceKind::Room { .. }));
    if is_room {
        Some(on.warp.outer_corners())
    } else {
        on.source_quad
    }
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

    /// A scene of pieces with these hours, all on one surface, crossing over `minutes`.
    fn scene(minutes: f64, pieces: &[(&str, Option<(f64, f64)>)]) -> Project {
        let mut p = demo_project();
        let (surf, src) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
        p.ambient.part_cross_minutes = minutes;
        p.ambient.pieces = pieces
            .iter()
            .map(|&(id, hours)| Piece {
                hours: hours.map(|(from, until)| crate::project::Hours { from, until }),
                ..Piece::new(id, &surf, &src)
            })
            .collect();
        p
    }

    /// The pieces drawn at `hour`, bottom first, each with how much of it is up.
    fn drawn(p: &Project, hour: f64) -> Vec<(String, f64)> {
        p.with_ambient_look(&Look::SCENE, Some(hour), None, &PresenceOutput::default())
            .surfaces
            .iter()
            .filter_map(|s| Some((s.id.strip_prefix("ambient-piece-")?.to_string(), s.opacity)))
            .collect()
    }

    fn assert_drawn(p: &Project, hour: f64, want: &[(&str, f64)]) {
        let got = drawn(p, hour);
        assert_eq!(got.len(), want.len(), "at {hour}: {got:?}");
        for ((id, up), (want_id, want_up)) in got.iter().zip(want) {
            assert_eq!(id, want_id, "at {hour}: {got:?}");
            assert!((up - want_up).abs() < 1e-3, "at {hour}: {got:?}");
        }
    }

    #[test]
    fn what_lies_over_what_does_not_change_while_a_picture_comes_in() {
        let (dusk, eve) = (Some((18.0, 20.0)), Some((20.0, 23.0)));
        let p = scene(6.0, &[("dusk", dusk), ("eve", eve), ("clock", None)]);
        assert_drawn(&p, 19.5, &[("dusk", 1.0), ("clock", 1.0)]);
        assert_drawn(&p, 19.95, &[("dusk", 0.5), ("eve", 0.5), ("clock", 1.0)]);
        assert_drawn(&p, 20.0, &[("eve", 1.0), ("clock", 1.0)]);
    }

    #[test]
    fn hours_of_their_own_cross_too_also_over_midnight_and_where_they_overlap() {
        // 21.5 is the start of no named part, and the late piece runs past midnight.
        let (early, late) = (Some((6.5, 21.5)), Some((21.5, 6.5)));
        let p = scene(6.0, &[("early", early), ("late", late)]);
        assert_drawn(&p, 21.45, &[("early", 0.5), ("late", 0.5)]);
        assert_drawn(&p, 23.99, &[("late", 1.0)]);
        assert_drawn(&p, 0.01, &[("late", 1.0)]);
        assert_drawn(&p, 6.45, &[("early", 0.5), ("late", 0.5)]);
        // A change at midnight itself: the crossfade is on the day before.
        let p = scene(6.0, &[("a", Some((12.0, 0.0))), ("b", Some((0.0, 12.0)))]);
        assert_drawn(&p, 23.95, &[("a", 0.5), ("b", 0.5)]);
        assert_drawn(&p, 0.0, &[("b", 1.0)]);
        // Two that overlap from 20 to 21: one comes while the other stays, then the other goes.
        let p = scene(6.0, &[("a", Some((18.0, 21.0))), ("b", Some((20.0, 23.0)))]);
        assert_drawn(&p, 19.95, &[("a", 1.0), ("b", 0.5)]);
        assert_drawn(&p, 20.5, &[("a", 1.0), ("b", 1.0)]);
        assert_drawn(&p, 20.95, &[("a", 0.5), ("b", 1.0)]);
    }

    #[test]
    fn a_stretch_shorter_than_the_crossfade_never_jumps() {
        let ids = ["a", "short", "b"];
        let hours = [(18.0, 20.0), (20.0, 20.25), (20.25, 23.0)];
        let p = scene(60.0, &[0, 1, 2].map(|i| (ids[i], Some(hours[i]))));
        assert_drawn(&p, 20.0, &[("short", 1.0)]);
        assert_drawn(&p, 20.125, &[("short", 0.5), ("b", 0.5)]);
        let up = |hour: f64| {
            let all = drawn(&p, hour);
            ids.map(|id| all.iter().find(|(i, _)| i == id).map_or(0.0, |(_, up)| *up))
        };
        // Every second from 18:30 to 21:00: 15 minutes is the steepest, 1/900 a second.
        let mut was = up(18.5);
        for second in 1..9000 {
            let hour = 18.5 + f64::from(second) / 3600.0;
            let is = up(hour);
            for i in 0..3 {
                let step = (was[i] - is[i]).abs();
                assert!(step < 2.0 / 900.0, "{} at {hour}: {step}", ids[i]);
            }
            let total: f64 = is.iter().sum();
            assert!((total - 1.0).abs() < 1e-3, "at {hour}: {total}");
            was = is;
        }
    }

    #[test]
    fn no_minutes_is_a_cut_on_the_hour() {
        let p = scene(0.0, &[("a", Some((18.0, 20.0))), ("b", Some((20.0, 23.0)))]);
        assert_drawn(&p, 19.9999, &[("a", 1.0)]);
        assert_drawn(&p, 20.0, &[("b", 1.0)]);
    }
}
