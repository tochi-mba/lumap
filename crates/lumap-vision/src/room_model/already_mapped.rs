//! Pure core model for the auto-mapped post-scan screen (`the-room-appears-already-mapped`).
//!
//! Turns a [`RoomModel`] into ready-to-confirm surface drafts with three plain trust words
//! ([`FaceTrust::Sure`], [`FaceTrust::CheckThis`], [`FaceTrust::Guess`]), spoken screen-reader
//! labels, one-tap toggle state, two-minute wall-outline hold/fade timing, and pre-click
//! `Split` / `Join` neighbour previews.

use super::model::{RoomFace, RoomModel};
use std::collections::{HashMap, HashSet};

/// Minimum count of `Sure` faces required before an empty show is mapped automatically.
pub const MIN_SURE_FOR_AUTO_MAP: usize = 3;
/// Maximum duration (seconds) outlines stay lit on the wall before fading automatically.
pub const MAX_WALL_HOLD_SECS: f64 = 120.0;
/// Fade-out window at the end of the wall hold (seconds).
const WALL_FADE_WINDOW_SECS: f64 = 10.0;
/// Maximum side error (camera px) allowed for a face to earn `Sure`.
pub const SURE_MAX_ERROR_PX: f64 = 1.0;
/// Undo history label used when accepting or auto-mapping the room.
pub const UNDO_LABEL: &str = "Map the room";
/// Secondary button label opening the manual view.
pub const CHOOSE_MYSELF_LABEL: &str = "Choose myself";
/// Helper text shown when every face has been toggled off.
pub const PICK_AT_LEAST_ONE_LABEL: &str = "Pick at least one";

/// Three-tier plain-English trust label shown beside every found face (never colour alone).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FaceTrust {
    /// Every side measured cleanly and within one camera pixel.
    Sure,
    /// One or two sides are doubtful and drawn dashed.
    CheckThis,
    /// Outline is mostly worked out; starts switched off until tapped.
    Guess,
}

impl FaceTrust {
    /// Plain-English trust word.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sure => "Sure",
            Self::CheckThis => "Check this",
            Self::Guess => "Guess",
        }
    }

    /// True when the outline should be drawn dashed so doubt reads without colour.
    #[must_use]
    pub const fn dashed(self) -> bool {
        !matches!(self, Self::Sure)
    }

    /// Whether a face starts switched on before the user taps anything.
    #[must_use]
    pub const fn default_on(self) -> bool {
        !matches!(self, Self::Guess)
    }
}

/// One found face ready to display on the finish photo and wall preview.
#[derive(Debug, Clone, PartialEq)]
pub struct MappedFaceDraft {
    /// Face identifier in [`RoomModel`].
    pub face_id: String,
    /// Display name (for example `"Door"`).
    pub name: String,
    /// Semantic kind (for example `"door"`, `"box"`, `"panel"`).
    pub kind: String,
    /// Trust tier (`Sure`, `Check this`, or `Guess`).
    pub trust: FaceTrust,
    /// Whether this face is currently switched on.
    pub on: bool,
    /// Plain-English explanation with no percentages.
    pub reason: String,
    /// Side labels needing a closer look (empty when `Sure`).
    pub doubtful_sides: Vec<String>,
    /// Optional physical dimensions `[width_cm, height_cm]` once scale is known.
    pub size_cm: Option<[f64; 2]>,
    /// Quad frame corners `[tl, tr, br, bl]` for preview drawing.
    pub frame: [[f64; 2]; 4],
}

impl MappedFaceDraft {
    /// Accessible spoken name (`"Door, on, sure, about 82 by 204 cm"`).
    #[must_use]
    pub fn spoken_label(&self) -> String {
        let state = if self.on { "on" } else { "off" };
        let trust = self.trust.label().to_ascii_lowercase();
        match self.size_cm {
            Some([w, h]) if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 => format!(
                "{}, {state}, {trust}, about {:.0} by {:.0} cm",
                self.name,
                w.round(),
                h.round()
            ),
            _ => format!("{}, {state}, {trust}", self.name),
        }
    }
}

/// Interior line or child face offered by one-click *Split*.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitChoice {
    /// Parent face identifier being split.
    pub face_id: String,
    /// Child face or interior line identifier defining the cut.
    pub cut_id: String,
    /// Plain label naming the cut target.
    pub label: String,
}

/// Neighbour sharing a line with a face, offered by one-click *Join* with a pre-click preview.
#[derive(Debug, Clone, PartialEq)]
pub struct JoinChoice {
    /// First face identifier.
    pub face_a: String,
    /// Neighbour face identifier sharing a line.
    pub face_b: String,
    /// Shared [`super::model::RoomLine::id`].
    pub shared_line_id: String,
    /// Preview bounding quad `[tl, tr, br, bl]` shown before the click.
    pub preview_frame: [[f64; 2]; 4],
}

/// Complete state of the auto-mapped confirmation screen.
#[derive(Debug, Clone, PartialEq)]
pub struct AlreadyMappedPlan {
    /// Drafts for all faces offered in the preview.
    pub faces: Vec<MappedFaceDraft>,
    /// True only when the show had zero surfaces AND at least [`MIN_SURE_FOR_AUTO_MAP`] were sure.
    pub auto_map_empty_show: bool,
    /// Count of `Sure` faces.
    pub sure_count: usize,
    /// Wall outline hold timeout in seconds (120 s max).
    pub wall_hold_secs: f64,
    /// Plain-English summary headline.
    pub headline: String,
    /// Primary confirmation button text (`"Use these 9"` or `"Use these"` when empty).
    pub primary_button: String,
    /// True when at least one face is switched on.
    pub can_accept: bool,
}

impl AlreadyMappedPlan {
    /// Toggles one face on or off by id and refreshes button text and accept state.
    pub fn toggle(&mut self, face_id: &str) -> bool {
        let Some(face) = self.faces.iter_mut().find(|f| f.face_id == face_id) else {
            return false;
        };
        face.on = !face.on;
        self.refresh_controls();
        true
    }

    /// Returns the IDs of all faces currently switched on.
    #[must_use]
    pub fn selected_ids(&self) -> Vec<String> {
        self.faces
            .iter()
            .filter(|f| f.on)
            .map(|f| f.face_id.clone())
            .collect()
    }

    /// Wall outline opacity (`1.0` while held, fading to `0.0` at [`MAX_WALL_HOLD_SECS`]).
    #[must_use]
    pub fn wall_alpha(&self, elapsed_secs: f64) -> f64 {
        if !elapsed_secs.is_finite() || elapsed_secs <= 0.0 {
            return 1.0;
        }
        let fade_start = self.wall_hold_secs - WALL_FADE_WINDOW_SECS;
        if elapsed_secs <= fade_start {
            1.0
        } else if elapsed_secs >= self.wall_hold_secs {
            0.0
        } else {
            (self.wall_hold_secs - elapsed_secs) / WALL_FADE_WINDOW_SECS
        }
    }

    fn refresh_controls(&mut self) {
        let count = self.faces.iter().filter(|f| f.on).count();
        self.can_accept = count > 0;
        self.primary_button = if count > 0 {
            format!("Use these {count}")
        } else {
            "Use these".into()
        };
    }
}

/// Classifies one [`RoomFace`] into `Sure`, `Check this`, or `Guess` with plain reasons.
#[must_use]
pub fn classify_face_trust(
    model: &RoomModel,
    face: &RoomFace,
    max_side_error_px: Option<f64>,
) -> (FaceTrust, String, Vec<String>) {
    const SIDE_NAMES: [&str; 4] = ["top side", "right side", "bottom side", "left side"];
    let mut doubtful = Vec::new();
    for (idx, line_id) in face.line_loop.iter().enumerate() {
        let name = SIDE_NAMES
            .get(idx)
            .copied()
            .map_or_else(|| format!("side {}", idx + 1), ToString::to_string);
        match model.line(line_id) {
            Some(line) if line.is_inferred() || line.seen < 0.5 => doubtful.push(name),
            None => doubtful.push(name),
            Some(_) => {}
        }
    }
    let error_high = max_side_error_px.is_some_and(|e| e.is_finite() && e > SURE_MAX_ERROR_PX);
    if face.sure < 0.45 || doubtful.len() >= 3 {
        let reason = "Mostly worked out from nearby edges. Tap to use it.".into();
        (FaceTrust::Guess, reason, doubtful)
    } else if !doubtful.is_empty() || error_high {
        let reason = if doubtful.is_empty() {
            "One edge may be slightly off. Check this outline.".into()
        } else {
            format!(
                "{}: hard to see. I used the other sides to place it.",
                doubtful.join(" and ")
            )
        };
        (FaceTrust::CheckThis, reason, doubtful)
    } else {
        (
            FaceTrust::Sure,
            "Every side measured cleanly.".into(),
            doubtful,
        )
    }
}

/// Builds the ready-to-confirm room-mapping plan from `model`.
///
/// Never auto-maps when `show_has_surfaces` is true or fewer than [`MIN_SURE_FOR_AUTO_MAP`]
/// faces are `Sure`.
#[must_use]
pub fn build_already_mapped_plan(
    model: &RoomModel,
    show_has_surfaces: bool,
    side_errors_px: &[(String, f64)],
) -> AlreadyMappedPlan {
    let err_map: HashMap<&str, f64> = side_errors_px
        .iter()
        .map(|(id, e)| (id.as_str(), *e))
        .collect();
    let mut faces = Vec::with_capacity(model.face.len());
    let mut sure_count = 0usize;
    for face in &model.face {
        let (trust, reason, doubtful_sides) =
            classify_face_trust(model, face, err_map.get(face.id.as_str()).copied());
        if trust == FaceTrust::Sure {
            sure_count += 1;
        }
        let on = trust.default_on();
        faces.push(MappedFaceDraft {
            face_id: face.id.clone(),
            name: face.name.clone(),
            kind: face.kind.clone(),
            trust,
            on,
            reason,
            doubtful_sides,
            size_cm: face.size,
            frame: face.frame,
        });
    }
    let auto_map_empty_show = !show_has_surfaces && sure_count >= MIN_SURE_FOR_AUTO_MAP;
    let on_count = faces.iter().filter(|f| f.on).count();
    let headline = if auto_map_empty_show {
        format!("lumap mapped {on_count} things for you. Undo takes them away.")
    } else if sure_count < MIN_SURE_FOR_AUTO_MAP {
        "Too few clear edges to map by itself. Check what was found, scan again, or choose myself."
            .into()
    } else {
        "Press a name, or the thing in the picture, to leave it out or use it.".into()
    };
    let mut plan = AlreadyMappedPlan {
        faces,
        auto_map_empty_show,
        sure_count,
        wall_hold_secs: MAX_WALL_HOLD_SECS,
        headline,
        primary_button: String::new(),
        can_accept: false,
    };
    plan.refresh_controls();
    plan
}

/// Lists interior child faces already present inside `face_id` for one-click *Split*.
#[must_use]
pub fn split_choices_for(model: &RoomModel, face_id: &str) -> Vec<SplitChoice> {
    model
        .face
        .iter()
        .filter(|f| f.parent.as_deref() == Some(face_id))
        .map(|child| SplitChoice {
            face_id: face_id.to_string(),
            cut_id: child.id.clone(),
            label: format!("Split off {}", child.name),
        })
        .collect()
}

/// Lists neighbours that share a line ID with `face_id`, with preview quads for one-click *Join*.
#[must_use]
pub fn join_choices_for(model: &RoomModel, face_id: &str) -> Vec<JoinChoice> {
    let Some(face) = model.face(face_id) else {
        return Vec::new();
    };
    let mine: HashSet<&str> = face.line_loop.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for other in &model.face {
        if other.id == face_id {
            continue;
        }
        let Some(shared) = other
            .line_loop
            .iter()
            .find(|lid| mine.contains(lid.as_str()))
        else {
            continue;
        };
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in face.frame.iter().chain(&other.frame) {
            x0 = x0.min(p[0]);
            y0 = y0.min(p[1]);
            x1 = x1.max(p[0]);
            y1 = y1.max(p[1]);
        }
        out.push(JoinChoice {
            face_a: face_id.to_string(),
            face_b: other.id.clone(),
            shared_line_id: shared.clone(),
            preview_frame: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
        });
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::room_model::{build_model, CandidateFace, EdgeHint, LineKind};
    use lumap_core::geom::Vec2;

    fn rect_cand(
        id: &str,
        name: &str,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        sure: f64,
    ) -> CandidateFace {
        CandidateFace {
            id: Some(id.into()),
            outline: vec![
                Vec2::new(x0, y0),
                Vec2::new(x1, y0),
                Vec2::new(x1, y1),
                Vec2::new(x0, y1),
            ],
            curve: None,
            kind: "box".into(),
            name: name.into(),
            name_from: "bench".into(),
            size: Some([82.0, 204.0]),
            sure,
            plane_fit: None,
            edge_hints: vec![
                EdgeHint {
                    kind: LineKind::Step,
                    seen: 1.0,
                    from: vec!["camera.png".into()],
                    behind: None,
                };
                4
            ],
        }
    }

    #[test]
    fn empty_show_auto_maps_with_three_sure_faces_and_existing_show_stays_untouched() {
        let model = build_model(
            "s",
            None,
            vec![
                rect_cand("f1", "Door", 10.0, 10.0, 90.0, 190.0, 0.95),
                rect_cand("f2", "Box", 120.0, 20.0, 200.0, 120.0, 0.90),
                rect_cand("f3", "Frame", 220.0, 20.0, 300.0, 120.0, 0.92),
            ],
        );
        let empty = build_already_mapped_plan(&model, false, &[]);
        assert!(empty.auto_map_empty_show);
        assert_eq!(empty.sure_count, 3);
        assert_eq!(empty.primary_button, "Use these 3");
        assert!(empty.headline.contains("Undo takes them away."));

        let existing = build_already_mapped_plan(&model, true, &[]);
        assert!(!existing.auto_map_empty_show);
    }

    #[test]
    fn poor_scan_refuses_auto_map() {
        let model = build_model(
            "s",
            None,
            vec![
                rect_cand("f1", "Door", 10.0, 10.0, 90.0, 190.0, 0.95),
                rect_cand("f2", "Guess", 120.0, 20.0, 200.0, 120.0, 0.20),
            ],
        );
        let plan = build_already_mapped_plan(&model, false, &[]);
        assert!(!plan.auto_map_empty_show);
        assert_eq!(plan.sure_count, 1);
        assert!(plan.headline.contains("Too few clear edges"));
        assert!(!plan.faces.iter().find(|f| f.face_id == "f2").unwrap().on);
    }

    #[test]
    fn toggle_spoken_label_and_wall_hold_fade() {
        let model = build_model(
            "s",
            None,
            vec![rect_cand("door", "Door", 10.0, 10.0, 90.0, 190.0, 0.95)],
        );
        let mut plan = build_already_mapped_plan(&model, true, &[]);
        assert_eq!(
            plan.faces[0].spoken_label(),
            "Door, on, sure, about 82 by 204 cm"
        );
        assert!(!plan.faces[0].trust.dashed());
        assert!(plan.toggle("door"));
        assert!(!plan.can_accept);
        assert_eq!(plan.primary_button, "Use these");
        assert_eq!(
            plan.faces[0].spoken_label(),
            "Door, off, sure, about 82 by 204 cm"
        );
        assert!((plan.wall_alpha(30.0) - 1.0).abs() < 1e-9);
        assert!((plan.wall_alpha(115.0) - 0.5).abs() < 1e-9);
        assert!((plan.wall_alpha(120.0) - 0.0).abs() < 1e-9);
    }

    #[test]
    fn split_and_join_choices_use_model_relations_and_shared_lines() {
        let mut model = build_model(
            "s",
            None,
            vec![
                rect_cand("door", "Door", 10.0, 10.0, 150.0, 220.0, 0.95),
                rect_cand("panel", "Panel", 30.0, 40.0, 120.0, 160.0, 0.92),
                rect_cand("side", "Side", 150.0, 10.0, 240.0, 220.0, 0.92),
            ],
        );
        let splits = split_choices_for(&model, "door");
        assert_eq!(splits.len(), 1);
        assert_eq!(splits[0].cut_id, "panel");

        // Share one line between `door` and `side` so Join offers it with preview frame.
        let shared = model.face("door").unwrap().line_loop[1].clone();
        model
            .face
            .iter_mut()
            .find(|f| f.id == "side")
            .unwrap()
            .line_loop[3] = shared.clone();
        let joins = join_choices_for(&model, "door");
        assert_eq!(joins.len(), 1);
        assert_eq!(joins[0].face_b, "side");
        assert!(model
            .face("door")
            .unwrap()
            .line_loop
            .contains(&joins[0].shared_line_id));
        assert!(model
            .face("side")
            .unwrap()
            .line_loop
            .contains(&joins[0].shared_line_id));
        assert!((joins[0].preview_frame[1][0] - 240.0).abs() < 1e-6);
    }
}
