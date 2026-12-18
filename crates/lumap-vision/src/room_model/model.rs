//! Schema types for `room.toml` planes, lines, corners, faces, rules, and edits.

use lumap_core::geom::Vec2;
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

/// Current `room.toml` schema version supported by this build.
pub const ROOM_MODEL_VERSION: u32 = 1;

/// Calm user-facing notice when `room.toml` was missing, damaged, or rebuilt from photos.
pub const REBUILT_NOTICE: &str = "remade from the photos";

/// Plain-English provenance message for the inferred fourth side of a four-sided face.
pub const INFERRED_FOURTH_SIDE: &str = "I worked this side out from the other three";

/// Complete geometric/semantic model of a scanned room.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomModel {
    /// Format version (`1`).
    #[serde(default = "default_version")]
    pub version: u32,
    /// Identifier of the scan that produced this model.
    #[serde(default)]
    pub scan_id: String,
    /// Detected planes (`[[plane]]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plane: Vec<RoomPlane>,
    /// Detected lines (`[[line]]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub line: Vec<RoomLine>,
    /// Detected corners (`[[corner]]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corner: Vec<RoomCorner>,
    /// Surfaces/faces referencing line loops (`[[face]]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub face: Vec<RoomFace>,
    /// Geometric constraints evaluated by the room solver (`[[rule]]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rule: Vec<RoomRule>,
    /// User corrections recorded in chronological order (`[[edit]]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edit: Vec<RoomEdit>,
}

fn default_version() -> u32 {
    ROOM_MODEL_VERSION
}

fn default_identity_mat3() -> [f64; 9] {
    [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
}

fn default_frame() -> [[f64; 2]; 4] {
    [[0.0; 2]; 4]
}

/// Optional 3-D pose of a fitted plane (`normal . p + distance = 0`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct PlanePose {
    /// Unit plane normal in room coordinates.
    pub normal: [f64; 3],
    /// Signed offset from the origin along `normal`.
    pub distance: f64,
}

/// Fitted planar surface in camera->projector coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomPlane {
    /// Stable plane identifier.
    pub id: String,
    /// Row-major 3x3 homography mapping camera pixels to projector pixels.
    #[serde(default = "default_identity_mat3")]
    pub map: [f64; 9],
    /// RMS planar reprojection error in projector pixels.
    #[serde(default)]
    pub error_px: f64,
    /// Number of valid correspondence readings supporting the plane.
    #[serde(default)]
    pub readings: usize,
    /// Share (`0..=1`) of readings inside the region that fit this plane.
    #[serde(default)]
    pub share_fitting: f64,
    /// Real planar fit quality (`0..=1`) combining inlier share and residual error.
    #[serde(default)]
    pub flat: f64,
    /// Optional 3-D pose once depth/focal length is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pose: Option<PlanePose>,
}

impl Default for RoomPlane {
    fn default() -> Self {
        Self {
            id: String::new(),
            map: default_identity_mat3(),
            error_px: 0.0,
            readings: 0,
            share_fitting: 0.0,
            flat: 0.0,
            pose: None,
        }
    }
}

/// Origin/physical kind of a detected edge line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    /// Paint or brightness boundary without a depth jump.
    #[default]
    Colour,
    /// Fold where two planes meet without stepping apart.
    Crease,
    /// Depth jump where one surface stands in front of another.
    Step,
    /// Projector frame or trim edge.
    Frame,
}

/// Detected edge line in room/projector coordinates (`x*cos(angle) + y*sin(angle) = offset`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomLine {
    /// Stable line identifier.
    pub id: String,
    /// Normal angle in radians.
    #[serde(default)]
    pub angle: f64,
    /// Signed perpendicular offset from origin along `(cos(angle), sin(angle))`.
    #[serde(default)]
    pub offset: f64,
    /// 2x2 covariance matrix for `(angle, offset)`.
    #[serde(default)]
    pub error: [[f64; 2]; 2],
    /// Physical edge classification.
    #[serde(default)]
    pub kind: LineKind,
    /// Identifier of the plane carrying this line.
    #[serde(default)]
    pub plane: String,
    /// Whether this edge continues behind an occluder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<bool>,
    /// Share (`0..=1`) of the line backed by real edge/depth points.
    #[serde(default)]
    pub seen: f64,
    /// Photos or camera views that directly observed this line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
}

impl RoomLine {
    /// Normalizes `(angle, offset)` into canonical `angle in [0, PI)` form.
    #[must_use]
    pub fn canonical(angle: f64, offset: f64) -> (f64, f64) {
        let mut a = angle.rem_euclid(TAU);
        let mut o = offset;
        if a >= PI {
            a -= PI;
            o = -o;
        }
        if (a - PI).abs() < 1e-12 {
            a = 0.0;
            o = -o;
        }
        (a, o)
    }

    /// Computes canonical `(angle, offset)` for the line passing through `a` and `b`.
    #[must_use]
    pub fn from_points(a: Vec2, b: Vec2) -> Option<(f64, f64)> {
        let d = b - a;
        let len = d.length();
        if !len.is_finite() || len < 1e-9 {
            return None;
        }
        let n = Vec2::new(-d.y / len, d.x / len);
        Some(Self::canonical(n.y.atan2(n.x), n.dot(a)))
    }

    /// Unit normal `(cos(angle), sin(angle))`.
    #[must_use]
    pub fn normal(&self) -> Vec2 {
        Vec2::new(self.angle.cos(), self.angle.sin())
    }

    /// Unit tangent `(-sin(angle), cos(angle))`.
    #[must_use]
    pub fn tangent(&self) -> Vec2 {
        Vec2::new(-self.angle.sin(), self.angle.cos())
    }

    /// Signed perpendicular distance from `p` to this line.
    #[must_use]
    pub fn signed_distance(&self, p: Vec2) -> f64 {
        self.normal().dot(p) - self.offset
    }

    /// Intersection point of two non-parallel lines.
    #[must_use]
    pub fn intersect(&self, other: &Self) -> Option<Vec2> {
        let (s1, c1) = self.angle.sin_cos();
        let (s2, c2) = other.angle.sin_cos();
        let det = c1 * s2 - s1 * c2;
        if !det.is_finite() || det.abs() < 1e-6 {
            return None;
        }
        let p = Vec2::new(
            (self.offset * s2 - s1 * other.offset) / det,
            (c1 * other.offset - self.offset * c2) / det,
        );
        p.is_finite().then_some(p)
    }

    /// True when this line was inferred rather than observed directly in any photo.
    #[must_use]
    pub fn is_inferred(&self) -> bool {
        self.seen <= 0.05 && self.from.is_empty()
    }
}

/// Corner intersection of two lines.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomCorner {
    /// Stable corner identifier.
    pub id: String,
    /// Intersecting line ids.
    pub lines: [String; 2],
    /// 2x2 spatial covariance matrix in projector pixels.
    #[serde(default)]
    pub error: [[f64; 2]; 2],
}

/// Optional curved boundary parameters for round or curved faces (e.g. a round lamp).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FaceCurve {
    /// Curve shape (`"circle"`, `"ellipse"`, `"bezier"`).
    #[serde(default)]
    pub kind: String,
    /// Centre in projector pixels.
    #[serde(default)]
    pub center: [f64; 2],
    /// Semi-axes `[rx, ry]` in projector pixels.
    #[serde(default)]
    pub radii: [f64; 2],
    /// Orientation angle in radians.
    #[serde(default)]
    pub angle: f64,
    /// Optional control points for spline curves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub control_points: Vec<[f64; 2]>,
}

/// Face bounded by a closed loop of line references.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomFace {
    /// Stable face identifier.
    pub id: String,
    /// Parent plane id.
    pub plane: String,
    /// Ordered line ids forming the closed boundary loop (`loop = [...]` in TOML).
    #[serde(rename = "loop", default)]
    pub line_loop: Vec<String>,
    /// Optional curve description when the light region is round or curved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<FaceCurve>,
    /// Flat rectangle corners `[top_left, top_right, bottom_right, bottom_left]` for drawing.
    #[serde(default = "default_frame")]
    pub frame: [[f64; 2]; 4],
    /// Optional parent face id (`door` for `panel`, `wall` for `door`, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Semantic kind (`"wall"`, `"door"`, `"panel"`, `"box"`, `"shelf"`, `"frame"`, `"lamp"`, `"object"`).
    #[serde(default)]
    pub kind: String,
    /// Human-readable name.
    #[serde(default)]
    pub name: String,
    /// Source of `name` (`"finder"`, `"user"`, `"rule"`, `"bench"`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name_from: String,
    /// Optional physical dimensions `[width, height]` once scale is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f64; 2]>,
    /// Overall confidence score (`0..=1`).
    #[serde(default)]
    pub sure: f64,
}

impl Default for RoomFace {
    fn default() -> Self {
        Self {
            id: String::new(),
            plane: String::new(),
            line_loop: Vec::new(),
            curve: None,
            frame: default_frame(),
            parent: None,
            kind: String::new(),
            name: String::new(),
            name_from: String::new(),
            size: None,
            sure: 0.0,
        }
    }
}

/// Constraint rule tested by the room solver.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomRule {
    /// Constraint type (`"parallel"`, `"perpendicular"`, `"collinear"`, `"equal_size"`, ...).
    #[serde(default)]
    pub kind: String,
    /// Participating line or face ids.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<String>,
    /// True when the constraint agreed with measurements and stayed active.
    #[serde(default)]
    pub kept: bool,
    /// Residual cost of enforcing this rule.
    #[serde(default)]
    pub cost: f64,
}

/// Kind of user correction recorded in `[[edit]]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditKind {
    /// Dragged a face, corner, or side line.
    #[default]
    Moved,
    /// Turned off or hid a suggested face.
    Off,
    /// Split or detached a child face from a parent.
    Split,
    /// Joined a face under a parent face.
    Join,
    /// Gave a face a user name.
    Renamed,
    /// Adjusted a face margin / inset.
    Margin,
}

/// One user correction stored in chronological order for deterministic replay.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomEdit {
    /// Edit action type.
    pub kind: EditKind,
    /// Target face id.
    pub target: String,
    /// Optional line id, parent id, or sub-action detail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Coordinate pairs in the face's frame or line endpoints.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub coords: Vec<[f64; 2]>,
    /// Optional text payload (e.g. new name for `Renamed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Optional scalar payload (e.g. margin in projector pixels).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
}

impl RoomModel {
    /// Creates an empty version-1 model for `scan_id`.
    #[must_use]
    pub fn new(scan_id: impl Into<String>) -> Self {
        Self {
            version: ROOM_MODEL_VERSION,
            scan_id: scan_id.into(),
            ..Default::default()
        }
    }

    /// Looks up a plane by id.
    #[must_use]
    pub fn plane(&self, id: &str) -> Option<&RoomPlane> {
        self.plane.iter().find(|p| p.id == id)
    }

    /// Looks up a line by id.
    #[must_use]
    pub fn line(&self, id: &str) -> Option<&RoomLine> {
        self.line.iter().find(|l| l.id == id)
    }

    /// Looks up a corner by id.
    #[must_use]
    pub fn corner(&self, id: &str) -> Option<&RoomCorner> {
        self.corner.iter().find(|c| c.id == id)
    }

    /// Looks up a face by id.
    #[must_use]
    pub fn face(&self, id: &str) -> Option<&RoomFace> {
        self.face.iter().find(|f| f.id == id)
    }

    /// Resolves a face's `loop` line ids into its closed polygon vertices.
    #[must_use]
    pub fn face_polygon(&self, face: &RoomFace) -> Option<Vec<Vec2>> {
        let n = face.line_loop.len();
        if n < 3 {
            return None;
        }
        let mut lines = Vec::with_capacity(n);
        for id in &face.line_loop {
            lines.push(self.line(id)?);
        }
        let mut verts = Vec::with_capacity(n);
        for i in 0..n {
            verts.push(lines[i].intersect(lines[(i + 1) % n])?);
        }
        Some(verts)
    }

    /// Validates all structural invariants of this room model.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        super::validate::validate(self)
    }

    /// Plain-English explanation for how `line_id` on `face_id` was determined from provenance.
    #[must_use]
    pub fn explain_line_for_face(&self, face_id: &str, line_id: &str) -> Option<String> {
        let face = self.face(face_id)?;
        let line = self.line(line_id)?;
        if !face.line_loop.iter().any(|id| id == line_id) {
            return None;
        }
        if face.line_loop.len() == 4 && line.is_inferred() {
            let others_seen = face
                .line_loop
                .iter()
                .filter(|id| id.as_str() != line_id)
                .filter_map(|id| self.line(id))
                .filter(|other| !other.is_inferred())
                .count();
            if others_seen == 3 {
                return Some(INFERRED_FOURTH_SIDE.to_string());
            }
        }
        if line.is_inferred() {
            return Some("Worked out from neighbouring sides.".to_string());
        }
        let pct = (line.seen.clamp(0.0, 1.0) * 100.0).round();
        if line.from.is_empty() {
            Some(format!("Backed by {pct:.0}% of real points."))
        } else {
            Some(format!(
                "Backed by {pct:.0}% of real points from {}.",
                line.from.join(", ")
            ))
        }
    }

    /// Plain-English explanations for every side in `face_id`'s `loop`.
    #[must_use]
    pub fn explain_face_sides(&self, face_id: &str) -> Vec<(String, String)> {
        let Some(face) = self.face(face_id) else {
            return Vec::new();
        };
        face.line_loop
            .iter()
            .filter_map(|line_id| {
                self.explain_line_for_face(face_id, line_id)
                    .map(|msg| (line_id.clone(), msg))
            })
            .collect()
    }

    /// Replays user corrections in chronological order over this model and stores them in `edit`.
    pub fn replay_edits(&mut self, edits: &[RoomEdit]) {
        for edit in edits {
            self.apply_single_edit(edit);
        }
        self.edit.extend(edits.iter().cloned());
    }

    fn apply_single_edit(&mut self, edit: &RoomEdit) {
        match edit.kind {
            EditKind::Renamed => {
                if let Some(face) = self.face.iter_mut().find(|f| f.id == edit.target) {
                    if let Some(name) = &edit.text {
                        face.name.clone_from(name);
                        face.name_from = "user".to_string();
                        face.sure = 1.0;
                    }
                }
            }
            EditKind::Moved => self.apply_moved_edit(edit),
            EditKind::Off => {
                let reparent_to = self.face(&edit.target).and_then(|f| f.parent.clone());
                self.face.retain(|f| f.id != edit.target);
                for face in &mut self.face {
                    if face.parent.as_deref() == Some(edit.target.as_str()) {
                        face.parent.clone_from(&reparent_to);
                    }
                }
            }
            EditKind::Split => {
                if let Some(face) = self.face.iter_mut().find(|f| f.id == edit.target) {
                    face.parent = edit
                        .detail
                        .as_ref()
                        .filter(|p| p.as_str() != edit.target)
                        .cloned();
                }
            }
            EditKind::Join => {
                if let Some(parent_id) = edit.detail.as_ref() {
                    if parent_id != &edit.target && self.face(parent_id).is_some() {
                        if let Some(face) = self.face.iter_mut().find(|f| f.id == edit.target) {
                            face.parent = Some(parent_id.clone());
                        }
                    }
                }
            }
            EditKind::Margin => self.apply_margin_edit(edit),
        }
    }

    fn apply_moved_edit(&mut self, edit: &RoomEdit) {
        if let Some(line_id) = edit.detail.as_deref() {
            let updated = if edit.coords.len() >= 2 {
                let a = Vec2::new(edit.coords[0][0], edit.coords[0][1]);
                let b = Vec2::new(edit.coords[1][0], edit.coords[1][1]);
                RoomLine::from_points(a, b)
            } else {
                None
            };
            if let Some(line) = self.line.iter_mut().find(|l| l.id == line_id) {
                if let Some((angle, offset)) = updated {
                    line.angle = angle;
                    line.offset = offset;
                } else if let Some([dx, dy]) = edit.coords.first().copied() {
                    let delta = line.normal().dot(Vec2::new(dx, dy));
                    line.offset += delta;
                }
                line.seen = 1.0;
                line.from = vec!["user".to_string()];
            }
            self.sync_frames_referencing_line(line_id);
            return;
        }
        if let Some(face) = self.face.iter_mut().find(|f| f.id == edit.target) {
            if edit.coords.len() >= 4 {
                for (dst, src) in face.frame.iter_mut().zip(&edit.coords) {
                    *dst = *src;
                }
            } else if let Some([dx, dy]) = edit.coords.first().copied() {
                for pt in &mut face.frame {
                    pt[0] += dx;
                    pt[1] += dy;
                }
            }
        }
    }

    fn apply_margin_edit(&mut self, edit: &RoomEdit) {
        let Some(margin) = edit.value else {
            return;
        };
        let Some(face) = self.face.iter_mut().find(|f| f.id == edit.target) else {
            return;
        };
        let center = face
            .frame
            .iter()
            .fold(Vec2::ZERO, |acc, p| acc + Vec2::new(p[0], p[1]))
            * 0.25;
        for pt in &mut face.frame {
            let v = Vec2::new(pt[0], pt[1]);
            let d = v - center;
            let len = d.length();
            if len > 1e-6 {
                let scale = ((len - margin) / len).max(0.1);
                let next = center + d * scale;
                *pt = [next.x, next.y];
            }
        }
    }

    fn sync_frames_referencing_line(&mut self, line_id: &str) {
        let updates: Vec<(usize, [[f64; 2]; 4])> = self
            .face
            .iter()
            .enumerate()
            .filter(|(_, f)| f.line_loop.iter().any(|id| id == line_id))
            .filter_map(|(idx, f)| {
                let poly = self.face_polygon(f)?;
                let rect = frame_from_polygon(&poly)?;
                Some((idx, rect))
            })
            .collect();
        for (idx, rect) in updates {
            self.face[idx].frame = rect;
        }
    }
}

/// Computes an upright 4-corner frame `[tl, tr, br, bl]` enclosing `poly`.
pub(crate) fn frame_from_polygon(poly: &[Vec2]) -> Option<[[f64; 2]; 4]> {
    if poly.len() < 3 {
        return None;
    }
    if poly.len() == 4 {
        let ordered = crate::features::order_quad([poly[0], poly[1], poly[2], poly[3]]);
        return Some([
            [ordered[0].x, ordered[0].y],
            [ordered[1].x, ordered[1].y],
            [ordered[2].x, ordered[2].y],
            [ordered[3].x, ordered[3].y],
        ]);
    }
    let (mut x0, mut y0, mut x1, mut y1) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for p in poly {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    Some([[x0, y0], [x1, y0], [x1, y1], [x0, y1]])
}
