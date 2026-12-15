//! What `stage.json` version 2 adds to the room's layout for a game engine: every surface's
//! corners as a flat list (Unity's `JsonUtility` cannot read nested arrays), its masks, its role
//! as the show chose it, the scanned room features, the companion's legibility map and the
//! located controller, each in shapes a plain JSON reader takes as they are.

use super::{stage_output_rects, surface_corners};
use crate::companion::{CellState, SafeMap, SafeSpot};
use crate::geom::{Homography, Vec2};
use crate::project::{Project, Surface};
use crate::warp::WarpKind;
use serde::{Deserialize, Serialize};

/// The `stage.json` format written now.
pub const STAGE_KIT_VERSION: u32 = 2;

/// The roles a surface can be given in a game, `"surface"` (nothing in particular) first.
pub const SURFACE_ROLES: [&str; 10] = [
    "surface", "wall", "floor", "ceiling", "door", "window", "portal", "pillar", "table", "screen",
];

/// One mask of a surface, on the stage canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageMask {
    /// The polygon's points `[x, y]`, normalised `0..=1` stage coordinates.
    pub points: Vec<[f32; 2]>,
    /// The same points as `x0, y0, x1, y1, ...` for readers without nested arrays.
    pub points_flat: Vec<f32>,
    /// Soft edge width, in the surface's own normalised units.
    pub feather: f32,
    /// True: the polygon is a hole (nothing shows inside). False: only the inside shows.
    pub subtract: bool,
}

/// One feature the room scan found (a ledge, a lip, a corner, clutter to keep dark).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageFeature {
    /// The scan's id for it (`"ledge-2"`).
    pub id: String,
    /// What it is (`"ledge"`, `"lip"`, `"upright"`, `"corner"`, `"clutter"`).
    pub kind: String,
    /// The projector it was found under.
    pub output_id: String,
    /// Its outline as `x0, y0, x1, y1, ...` in normalised stage coordinates.
    pub outline_flat: Vec<f32>,
    /// True when light should not land on it.
    pub keep_dark: bool,
    /// How sure the scan is, `0..=1`.
    pub score: f32,
}

/// One good place to put text or a character, from the companion's legibility map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageSafeSpot {
    /// Centre on the stage canvas, `0..=1`.
    pub stage_x: f32,
    /// Centre on the stage canvas, `0..=1`.
    pub stage_y: f32,
    /// The surface under it (`""` for none).
    pub surface: String,
    /// How readable it is there, `0..=1`.
    pub legibility: f32,
}

/// The companion's legibility grid for one projector: where on it text stays sharp, lit and
/// clear of clutter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageSafeMap {
    /// The projector the grid covers, corner to corner.
    pub output_id: String,
    /// Columns.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// Readability per cell, row by row from the top, `0..=1`.
    pub legibility: Vec<f32>,
    /// What each cell is (`"clear"`, `"auto_blur"`, `"auto_shadow"`, `"auto_clutter"`,
    /// `"unmapped"`, `"user_dead_zone"`), row by row from the top.
    pub cells: Vec<String>,
    /// The best spots, best first.
    pub spots: Vec<StageSafeSpot>,
}

/// Where the controller was last located, flat and always present (`located` false when never).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StageController {
    /// True once the controller has been located in the room.
    pub located: bool,
    /// Its place on the stage canvas, `0..=1`.
    pub stage_x: f32,
    /// Its place on the stage canvas, `0..=1`.
    pub stage_y: f32,
    /// The surface it sits on (`""` for none).
    pub surface_id: String,
    /// How sure the location is, `0..=1`.
    pub confidence: f32,
}

/// `[x0, y0, x1, y1, ...]` of four corners.
#[must_use]
pub fn flatten_corners(corners: &[[f32; 2]; 4]) -> [f32; 8] {
    let mut flat = [0.0; 8];
    for (i, c) in corners.iter().enumerate() {
        flat[i * 2] = c[0];
        flat[i * 2 + 1] = c[1];
    }
    flat
}

/// Where the surface-space point `uv` lands on its projector, `0..=1`.
fn surface_to_output(surface: &Surface, uv: Vec2) -> Option<Vec2> {
    match &surface.warp {
        WarpKind::Quad(_) => Homography::unit_square_to(surface_corners(surface))
            .ok()?
            .map(uv),
        WarpKind::Bezier(b) => Some(b.evaluate(uv.x, uv.y)),
    }
}

/// A surface's masks on the stage canvas. With the game given this one surface, the picture is
/// the surface corner to corner, so the masks stay in its own space.
#[must_use]
pub fn stage_masks(project: &Project, surface: &Surface, whole_picture: bool) -> Vec<StageMask> {
    let (rects, [min_x, min_y, stage_w, stage_h]) = stage_output_rects(project);
    let rect = rects.get(&surface.output).copied();
    surface
        .masks
        .iter()
        .map(|m| {
            let points: Vec<[f32; 2]> = m
                .points
                .iter()
                .filter_map(|&p| {
                    if whole_picture {
                        return Some([p.x.clamp(0.0, 1.0) as f32, p.y.clamp(0.0, 1.0) as f32]);
                    }
                    let [ox, oy, ow, oh] = rect?;
                    let o = surface_to_output(surface, p)?;
                    let sx = ((ox + o.x * ow - min_x) / stage_w).clamp(0.0, 1.0);
                    let sy = ((oy + o.y * oh - min_y) / stage_h).clamp(0.0, 1.0);
                    (sx.is_finite() && sy.is_finite()).then_some([sx as f32, sy as f32])
                })
                .collect();
            let points_flat = points.iter().flat_map(|p| [p[0], p[1]]).collect();
            StageMask {
                points,
                points_flat,
                feather: m.feather as f32,
                subtract: m.subtract,
            }
        })
        .collect()
}

/// A scanned room feature, its outline in projector space taken onto the stage canvas.
#[must_use]
pub fn stage_feature(
    project: &Project,
    output_id: &str,
    feature: (&str, &str, &[Vec2]),
    keep_dark: bool,
    score: f64,
) -> StageFeature {
    let (id, kind, outline) = feature;
    let outline_flat = outline
        .iter()
        .flat_map(|p| {
            let [x, y] = super::stage_point_for_output(project, output_id, [p.x, p.y]);
            [x as f32, y as f32]
        })
        .collect();
    StageFeature {
        id: id.to_string(),
        kind: kind.to_string(),
        output_id: output_id.to_string(),
        outline_flat,
        keep_dark,
        score: score.clamp(0.0, 1.0) as f32,
    }
}

/// The JSON name of a legibility cell's state.
#[must_use]
pub fn cell_name(cell: CellState) -> &'static str {
    match cell {
        CellState::Clear => "clear",
        CellState::AutoBlur => "auto_blur",
        CellState::AutoShadow => "auto_shadow",
        CellState::AutoClutter => "auto_clutter",
        CellState::Unmapped => "unmapped",
        CellState::UserDeadZone => "user_dead_zone",
    }
}

impl StageSafeMap {
    /// The companion's legibility map of `output_id`, its spots taken onto the stage canvas.
    #[must_use]
    pub fn from_safe_map(
        project: &Project,
        output_id: &str,
        map: &SafeMap,
        spots: &[SafeSpot],
    ) -> Self {
        let spots = spots
            .iter()
            .map(|s| {
                let [x, y] = super::stage_point_for_output(
                    project,
                    output_id,
                    [f64::from(s.x), f64::from(s.y)],
                );
                StageSafeSpot {
                    stage_x: x as f32,
                    stage_y: y as f32,
                    surface: s.surface.clone().unwrap_or_default(),
                    legibility: s.legibility.clamp(0.0, 1.0),
                }
            })
            .collect();
        Self {
            output_id: output_id.to_string(),
            width: u32::try_from(map.width).unwrap_or(u32::MAX),
            height: u32::try_from(map.height).unwrap_or(u32::MAX),
            legibility: map.legibility.clone(),
            cells: map
                .cells
                .iter()
                .map(|&c| cell_name(c).to_string())
                .collect(),
            spots,
        }
    }
}

impl StageController {
    /// The flat form of a located controller.
    #[must_use]
    pub fn of(location: Option<&super::ControllerLocation>) -> Self {
        location.map_or_else(Self::default, |l| Self {
            located: true,
            stage_x: l.stage_pos[0].clamp(0.0, 1.0) as f32,
            stage_y: l.stage_pos[1].clamp(0.0, 1.0) as f32,
            surface_id: l.surface_id.clone().unwrap_or_default(),
            confidence: l.confidence.clamp(0.0, 1.0) as f32,
        })
    }
}
