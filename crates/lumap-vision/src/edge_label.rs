//! Evidence-based classification of fitted edges into physical kinds.
//!
//! Combines geometry (depth jump along the allowed direction, slope change, optional 3D fold
//! angle), photometric ratios from projector-only (`W - B`) and room-only (`B`) true-light
//! strips, colour ratios, shadow confirmation, direct/indirect glare cues, picture-border
//! proximity, and an optional second-look persistence check.
//!
//! Each evidence row contributes additive log-likelihoods. When the best kind fails to lead
//! the runner-up by [`UNSURE_MARGIN`] (3.0, roughly 20:1 odds), the result is honestly
//! [`EdgeKind::Unsure`]. Missing or inapplicable rows (such as the depth-jump row on a side
//! parallel to the projector-camera jump direction) are omitted rather than counted against any
//! kind.

/// Minimum log-likelihood lead required over the runner-up before committing to a kind.
pub const UNSURE_MARGIN: f64 = 3.0;

/// Distance (projector pixels) within which an edge is treated as the picture's own rim.
pub const PICTURE_BORDER_PX: f64 = 3.0;

/// Minimum 3D plane-angle difference (degrees) that speaks for a crease when pose is known.
pub const FOLD_ANGLE_MIN_DEG: f64 = 5.0;

/// Exact button wording offered beside a dropped shape so a wrong call costs one click.
pub const USE_ANYWAY_LABEL: &str = "Use it anyway";

/// Classified physical origin of a fitted edge or side segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EdgeKind {
    /// Depth jump where an object stands off from what lies behind it.
    Step,
    /// Continuous surface whose slope changes (fold, corner, or bevel).
    Crease,
    /// Flat colour, paint, or print change with no depth jump or fold.
    FlatPaint,
    /// Shadow cast by room lighting rather than the projector.
    RoomShadow,
    /// Shadow cast where the projector beam is blocked.
    ProjectorShadow,
    /// Specular reflection, shine, or bounced light.
    Reflection,
    /// Outer rim of the projected picture itself.
    PictureBorder,
    /// Evidence does not separate the top two kinds decisively.
    Unsure,
}

impl EdgeKind {
    /// Concrete non-unsure kinds in canonical scoring order.
    pub const CONCRETE: [Self; 7] = [
        Self::Step,
        Self::Crease,
        Self::FlatPaint,
        Self::RoomShadow,
        Self::ProjectorShadow,
        Self::Reflection,
        Self::PictureBorder,
    ];

    /// Plain-English label shown when explaining why a candidate shape was left out.
    ///
    /// Returns `None` for kinds that stay eligible (`Step`, `Crease`, `Unsure`).
    #[must_use]
    pub const fn dropped_reason(self) -> Option<&'static str> {
        match self {
            Self::RoomShadow | Self::ProjectorShadow => Some("Left out: this is a shadow"),
            Self::FlatPaint => Some("Left out: this is a picture on something flat"),
            Self::Reflection => Some("Left out: this is a shine"),
            Self::PictureBorder => Some("Left out: this is the edge of the projected picture"),
            Self::Step | Self::Crease | Self::Unsure => None,
        }
    }

    /// Plain-English short name suitable for expert tables (never leaks solver jargon).
    #[must_use]
    pub const fn plain_name(self) -> &'static str {
        match self {
            Self::Step => "raised edge",
            Self::Crease => "corner or fold",
            Self::FlatPaint => "picture or paint on a flat surface",
            Self::RoomShadow => "room shadow",
            Self::ProjectorShadow => "projector shadow",
            Self::Reflection => "shine or reflection",
            Self::PictureBorder => "edge of the projected picture",
            Self::Unsure => "unsure",
        }
    }

    /// Finder priority weight (`step = 3`, `crease = 2`, `flat/unsure = 1`, dropped = `0`).
    #[must_use]
    pub const fn finder_weight(self) -> u8 {
        match self {
            Self::Step => 3,
            Self::Crease => 2,
            Self::FlatPaint | Self::Unsure => 1,
            Self::RoomShadow | Self::ProjectorShadow | Self::Reflection | Self::PictureBorder => 0,
        }
    }

    /// True when this edge may bound a surface.
    ///
    /// Closed flat-paint shapes bound a surface only when outermost (flush door, poster, panel),
    /// never as detail inside another surface. Shadows, reflections, and picture borders never
    /// create surfaces.
    #[must_use]
    pub const fn can_bound_surface(self, is_outermost_closed: bool) -> bool {
        match self {
            Self::Step | Self::Crease | Self::Unsure => true,
            Self::FlatPaint => is_outermost_closed,
            Self::RoomShadow | Self::ProjectorShadow | Self::Reflection | Self::PictureBorder => {
                false
            }
        }
    }
}

/// Measured evidence sampled from strips 2 to 6 px on each side of a fitted edge.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EdgeEvidence {
    /// Depth jump along the allowed jump direction divided by its error (`None` if parallel
    /// to the jump direction or unavailable).
    pub depth_jump_z: Option<f64>,
    /// Slope change across the edge divided by its error (`None` if unavailable).
    pub slope_change_z: Option<f64>,
    /// Optional 3D dihedral angle between side planes in degrees when camera pose is known.
    pub plane_fold_deg: Option<f64>,
    /// Brightness ratio across the edge in projector-only light (`W - B`, positive).
    pub proj_light_ratio: Option<f64>,
    /// Brightness ratio across the edge in room light only (`B`, positive).
    pub room_light_ratio: Option<f64>,
    /// Colour ratio difference (`|d(R/G)| + |d(B/G)|`) at equal brightness.
    pub chroma_diff: Option<f64>,
    /// Share (`0..=1`) of expected neighbourhood projector light missing on the dark side.
    pub proj_dark_side_fraction: Option<f64>,
    /// True when shadow-outline geometry confirms a projector shadow begins at this edge.
    pub shadow_outline_confirmed: bool,
    /// Strength (`0..=1`) of an edge present in white light yet missing in direct stripes.
    pub indirect_minus_direct: Option<f64>,
    /// Share (`0..=1`) of readings along the edge flagged shiny or disagreeing.
    pub shiny_trouble_fraction: Option<f64>,
    /// Distance (projector px) from the projected picture's outer border.
    pub projector_border_dist_px: Option<f64>,
    /// Optional second-look persistence check: `Some(true)` means the edge vanished when the
    /// camera moved (shine); `Some(false)` means it stayed fixed in projector space.
    pub vanished_on_second_look: Option<bool>,
}

/// Classification result with honest confidence and margin over the runner-up kind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeLabel {
    /// Winning physical kind (or [`EdgeKind::Unsure`] when margin `< UNSURE_MARGIN`).
    pub kind: EdgeKind,
    /// Best concrete kind even when [`Self::kind`] falls back to [`EdgeKind::Unsure`].
    pub top_candidate: EdgeKind,
    /// Runner-up concrete kind.
    pub runner_up: EdgeKind,
    /// Log-likelihood margin between `top_candidate` and `runner_up`.
    pub margin: f64,
    /// Softmax probability (`0..=1`) assigned to `top_candidate`.
    pub confidence: f64,
    /// Plain-English reason if a shape bounded by this edge is dropped.
    pub dropped_reason: Option<&'static str>,
}

/// Three-part classification along a single side (since kind can change halfway).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SideThirdsLabel {
    /// Labels for the first, middle, and final thirds of the side.
    pub thirds: [EdgeLabel; 3],
    /// Overall consensus label across the side.
    pub overall: EdgeLabel,
    /// True when the confident thirds disagree on physical kind.
    pub changed_along_side: bool,
}

/// Classifies one edge or segment from its measured [`EdgeEvidence`].
#[must_use]
pub fn classify_edge(ev: &EdgeEvidence) -> EdgeLabel {
    let mut scores = [0.0_f64; 7];
    score_geometry(ev, &mut scores);
    score_photometry(ev, &mut scores);
    score_shadows_glare_border(ev, &mut scores);
    score_second_look(ev, &mut scores);
    finalize_label(&scores)
}

/// Classifies a side in three segments and returns both per-third and overall labels.
#[must_use]
pub fn classify_side_thirds(thirds: &[EdgeEvidence; 3]) -> SideThirdsLabel {
    let labels = [
        classify_edge(&thirds[0]),
        classify_edge(&thirds[1]),
        classify_edge(&thirds[2]),
    ];
    let mut combined = [0.0_f64; 7];
    for seg in thirds {
        let mut local = [0.0_f64; 7];
        score_geometry(seg, &mut local);
        score_photometry(seg, &mut local);
        score_shadows_glare_border(seg, &mut local);
        score_second_look(seg, &mut local);
        for (dst, src) in combined.iter_mut().zip(local) {
            *dst += src;
        }
    }
    let overall = finalize_label(&combined);
    let mut first_confident: Option<EdgeKind> = None;
    let mut changed_along_side = false;
    for l in &labels {
        if l.kind == EdgeKind::Unsure {
            continue;
        }
        if let Some(prev) = first_confident {
            if prev != l.kind {
                changed_along_side = true;
            }
        } else {
            first_confident = Some(l.kind);
        }
    }
    SideThirdsLabel {
        thirds: labels,
        overall,
        changed_along_side,
    }
}

fn score_geometry(ev: &EdgeEvidence, s: &mut [f64; 7]) {
    // 0: Step, 1: Crease, 2: FlatPaint, 3: RoomShadow, 4: ProjectorShadow, 5: Reflection, 6: Border
    if let Some(jz) = ev.depth_jump_z.filter(|v| v.is_finite()) {
        let z = jz.abs();
        if z >= 3.0 {
            let bonus = (z - 2.0).min(6.0);
            s[0] += 3.5 + bonus;
            s[2] -= 3.0;
            s[3] -= 2.5;
            s[5] -= 2.0;
        } else if z <= 1.2 {
            s[0] -= 2.0;
        }
    }
    if let Some(sz) = ev.slope_change_z.filter(|v| v.is_finite()) {
        let z = sz.abs();
        if z >= 3.0 {
            let bonus = (z - 2.0).min(5.0);
            s[1] += 3.2 + bonus;
            s[2] -= 2.5;
            s[3] -= 2.0;
        } else if z <= 1.2 {
            s[1] -= 1.2;
        }
    }
    if let Some(deg) = ev.plane_fold_deg.filter(|v| v.is_finite()) {
        let d = deg.abs();
        if d >= FOLD_ANGLE_MIN_DEG {
            s[1] += 2.8 + ((d - FOLD_ANGLE_MIN_DEG) / 10.0).min(3.5);
            s[2] -= 2.0;
        } else if d < 2.0 {
            s[1] -= 1.0;
        }
    }
}

fn score_photometry(ev: &EdgeEvidence, s: &mut [f64; 7]) {
    let proj_log = positive_log_ratio(ev.proj_light_ratio);
    let room_log = positive_log_ratio(ev.room_light_ratio);
    if let (Some(p), Some(r)) = (proj_log, room_log) {
        let p_abs = p.abs();
        let r_abs = r.abs();
        if p_abs > 0.18 && r_abs > 0.18 && (p - r).abs() < 0.25 {
            // Both projector-only and room-only light jump similarly: real paint or print.
            s[2] += 4.2;
            s[3] -= 2.0;
        } else if r_abs > 0.22 && p_abs < 0.10 {
            // Room light jumps while projector light stays flat: room lamp shadow.
            s[3] += 5.2;
            s[2] -= 2.5;
            s[0] -= 1.5;
        }
    } else if let Some(r) = room_log {
        if r.abs() > 0.30 {
            s[3] += 1.5;
        }
    }
    if let Some(c) = ev.chroma_diff.filter(|v| v.is_finite() && *v >= 0.0) {
        if c > 0.08 {
            s[2] += 2.6 + (c * 8.0).min(3.0);
            s[3] -= 1.8;
            s[4] -= 1.5;
        }
    }
}

fn score_shadows_glare_border(ev: &EdgeEvidence, s: &mut [f64; 7]) {
    if let Some(frac) = ev.proj_dark_side_fraction.filter(|v| v.is_finite()) {
        let f = frac.clamp(0.0, 1.0);
        if f > 0.65 {
            s[4] += 4.0
                + if ev.shadow_outline_confirmed {
                    3.5
                } else {
                    0.0
                };
            s[2] -= 1.5;
        }
    } else if ev.shadow_outline_confirmed {
        s[4] += 4.5;
    }

    if let Some(ind) = ev.indirect_minus_direct.filter(|v| v.is_finite()) {
        let v = ind.clamp(0.0, 1.0);
        if v > 0.35 {
            s[5] += 3.5 + v * 3.0;
            s[2] -= 1.5;
        }
    }
    if let Some(tr) = ev.shiny_trouble_fraction.filter(|v| v.is_finite()) {
        let v = tr.clamp(0.0, 1.0);
        if v > 0.30 {
            s[5] += 3.2 + v * 2.8;
        }
    }

    if let Some(dist) = ev.projector_border_dist_px.filter(|v| v.is_finite()) {
        if (0.0..=PICTURE_BORDER_PX).contains(&dist) {
            s[6] += 8.0;
        }
    }
}

fn score_second_look(ev: &EdgeEvidence, s: &mut [f64; 7]) {
    match ev.vanished_on_second_look {
        Some(true) => {
            s[5] += 6.5;
            s[0] -= 3.0;
            s[2] -= 3.0;
        }
        Some(false) => {
            s[5] -= 3.5;
        }
        None => {}
    }
}

fn positive_log_ratio(ratio: Option<f64>) -> Option<f64> {
    let r = ratio?;
    (r.is_finite() && r > 1e-4).then(|| r.ln())
}

fn finalize_label(scores: &[f64; 7]) -> EdgeLabel {
    let mut best_idx = 0usize;
    let mut second_idx = 1usize;
    if scores[1] > scores[0] {
        best_idx = 1;
        second_idx = 0;
    }
    for (idx, &val) in scores.iter().enumerate().skip(2) {
        if val > scores[best_idx] {
            second_idx = best_idx;
            best_idx = idx;
        } else if val > scores[second_idx] {
            second_idx = idx;
        }
    }
    let best_score = scores[best_idx];
    let margin = best_score - scores[second_idx];
    let sum_exp: f64 = scores.iter().map(|&v| (v - best_score).exp()).sum();
    let confidence = if sum_exp.is_finite() && sum_exp > 0.0 {
        (1.0 / sum_exp).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let top_candidate = EdgeKind::CONCRETE[best_idx];
    let runner_up = EdgeKind::CONCRETE[second_idx];
    let kind = if margin >= UNSURE_MARGIN {
        top_candidate
    } else {
        EdgeKind::Unsure
    };
    EdgeLabel {
        kind,
        top_candidate,
        runner_up,
        margin,
        confidence,
        dropped_reason: kind.dropped_reason(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_step_crease_and_picture_border() {
        let step = classify_edge(&EdgeEvidence {
            depth_jump_z: Some(5.5),
            ..EdgeEvidence::default()
        });
        assert_eq!(step.kind, EdgeKind::Step);
        assert_eq!(step.dropped_reason, None);
        assert_eq!(step.kind.finder_weight(), 3);

        let crease = classify_edge(&EdgeEvidence {
            depth_jump_z: Some(0.2),
            slope_change_z: Some(5.0),
            plane_fold_deg: Some(25.0),
            ..EdgeEvidence::default()
        });
        assert_eq!(crease.kind, EdgeKind::Crease);
        assert_eq!(crease.kind.finder_weight(), 2);

        let rim = classify_edge(&EdgeEvidence {
            projector_border_dist_px: Some(1.5),
            ..EdgeEvidence::default()
        });
        assert_eq!(rim.kind, EdgeKind::PictureBorder);
        assert_eq!(
            rim.dropped_reason,
            Some("Left out: this is the edge of the projected picture")
        );
    }

    #[test]
    fn separates_flat_paint_from_room_and_projector_shadows() {
        let paint = classify_edge(&EdgeEvidence {
            depth_jump_z: Some(0.1),
            proj_light_ratio: Some(1.8),
            room_light_ratio: Some(1.75),
            chroma_diff: Some(0.28),
            ..EdgeEvidence::default()
        });
        assert_eq!(paint.kind, EdgeKind::FlatPaint);
        assert_eq!(
            paint.dropped_reason,
            Some("Left out: this is a picture on something flat")
        );
        assert!(paint.kind.can_bound_surface(true));
        assert!(!paint.kind.can_bound_surface(false));

        let room_shadow = classify_edge(&EdgeEvidence {
            depth_jump_z: Some(0.2),
            proj_light_ratio: Some(1.02),
            room_light_ratio: Some(2.1),
            ..EdgeEvidence::default()
        });
        assert_eq!(room_shadow.kind, EdgeKind::RoomShadow);
        assert_eq!(
            room_shadow.dropped_reason,
            Some("Left out: this is a shadow")
        );
        assert!(!room_shadow.kind.can_bound_surface(true));

        let proj_shadow = classify_edge(&EdgeEvidence {
            proj_dark_side_fraction: Some(0.9),
            shadow_outline_confirmed: true,
            ..EdgeEvidence::default()
        });
        assert_eq!(proj_shadow.kind, EdgeKind::ProjectorShadow);
        assert_eq!(
            proj_shadow.dropped_reason,
            Some("Left out: this is a shadow")
        );
        assert!(!proj_shadow.kind.can_bound_surface(true));
    }

    #[test]
    fn detects_reflection_and_honest_unsure() {
        let shine = classify_edge(&EdgeEvidence {
            indirect_minus_direct: Some(0.75),
            shiny_trouble_fraction: Some(0.6),
            vanished_on_second_look: Some(true),
            ..EdgeEvidence::default()
        });
        assert_eq!(shine.kind, EdgeKind::Reflection);
        assert_eq!(shine.dropped_reason, Some("Left out: this is a shine"));
        assert_eq!(shine.kind.finder_weight(), 0);

        let unsure = classify_edge(&EdgeEvidence::default());
        assert_eq!(unsure.kind, EdgeKind::Unsure);
        assert_eq!(unsure.dropped_reason, None);
        assert!(unsure.margin < UNSURE_MARGIN);
    }

    #[test]
    fn side_parallel_to_jump_direction_omits_jump_row() {
        let paint_parallel = classify_edge(&EdgeEvidence {
            depth_jump_z: None,
            proj_light_ratio: Some(1.9),
            room_light_ratio: Some(1.88),
            chroma_diff: Some(0.22),
            ..EdgeEvidence::default()
        });
        assert_eq!(paint_parallel.kind, EdgeKind::FlatPaint);
        assert!(paint_parallel.margin >= UNSURE_MARGIN);
    }

    #[test]
    fn classify_side_thirds_flags_kind_change_halfway() {
        let step_ev = EdgeEvidence {
            depth_jump_z: Some(5.0),
            ..EdgeEvidence::default()
        };
        let shadow_ev = EdgeEvidence {
            proj_dark_side_fraction: Some(0.88),
            shadow_outline_confirmed: true,
            ..EdgeEvidence::default()
        };
        let split = classify_side_thirds(&[step_ev, step_ev, shadow_ev]);
        assert!(split.changed_along_side);
        assert_eq!(split.thirds[0].kind, EdgeKind::Step);
        assert_eq!(split.thirds[2].kind, EdgeKind::ProjectorShadow);
        assert_eq!(split.overall.kind, EdgeKind::Step);
    }
}
