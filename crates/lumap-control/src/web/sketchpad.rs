//! Pure HTTP parsers, role guards, and wire payload builders for the Live Phone Wall
//! Sketchpad & Laser Ink API.
//!
//! Endpoints:
//! - `GET /api/sketch`
//! - `POST /api/sketch/stroke`
//! - `POST /api/sketch/undo`
//! - `POST /api/sketch/clear`
//! - `POST /api/sketch/guest`

use super::roles::RemoteRole;
use super::routes::ParsedWebRequest;
use super::FORBIDDEN;
use lumap_core::sketchpad::{
    accent_color_for_client, decimate_stroke_points, SketchBrush, SketchConfig, SketchStroke,
    SketchThickness, DEFAULT_DECIMATE_EPSILON, MAX_POINTS_PER_STROKE, PROJECTOR_PALETTE,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_STROKE_ID: AtomicU64 = AtomicU64::new(1);

fn next_stroke_id() -> String {
    format!("sk-{}", NEXT_STROKE_ID.fetch_add(1, Ordering::Relaxed))
}

/// Subtle item outline preview shown inside a wall's sketchpad canvas on the Phone Remote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SketchSurfaceItemPreview {
    /// Item id.
    pub id: String,
    /// Human-readable item label.
    pub label: String,
    /// Item category slug (`"piece"`, `"pin"`, `"button"`, `"companion"`).
    pub kind: String,
    /// Optional normalised `[x, y, w, h]` footprint in surface UV space.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<[f64; 4]>,
}

/// Aspect-matched surface descriptor published to the Phone Remote sketchpad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SketchSurfaceInfo {
    /// Surface id.
    pub id: String,
    /// Human-readable wall name.
    pub name: String,
    /// Calibrated or edge-derived physical aspect ratio (`width / height`).
    pub aspect: f64,
    /// Number of persistent strokes currently saved on this wall.
    pub stroke_count: usize,
    /// Subtle wall items sitting on this surface for outline alignment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<SketchSurfaceItemPreview>,
}

/// Validated sketchpad mutation emitted by [`handle_sketch_json_route`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum SketchRouteAction {
    /// Draw a `LaserInk`, `KeepSketch`, or `Eraser` stroke onto `stroke.surface_id`.
    DrawStroke {
        /// Sanitised, UV-clamped stroke.
        stroke: SketchStroke,
    },
    /// Undo the most recent persistent stroke on `surface_id`.
    UndoStroke {
        /// Target surface id.
        surface_id: String,
    },
    /// Clear all persistent and ephemeral strokes on `surface_id`.
    ClearWall {
        /// Target surface id.
        surface_id: String,
    },
    /// Update host guest-sketching toggle and optional surface whitelist.
    SetGuestAccess {
        /// Whether `Guest` links may draw on whitelisted (or all) walls.
        allow_guest_sketch: bool,
        /// Optional replacement whitelist of allowed `surface_id`s.
        allowed_surfaces: Option<Vec<String>>,
    },
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct StrokeBody {
    id: Option<String>,
    surface: String,
    brush: Option<String>,
    thickness: Option<String>,
    color: Option<[u8; 3]>,
    points: Vec<[f64; 2]>,
    client_id: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct SurfaceBody {
    surface: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct GuestAccessBody {
    allow_guest_sketch: bool,
    allowed_surfaces: Option<Vec<String>>,
}

/// True when `role` may read the Phone Remote sketchpad snapshot (`Full`, `Room`, or `Guest`).
#[must_use]
pub const fn role_may_read_sketch(role: RemoteRole) -> bool {
    matches!(
        role,
        RemoteRole::Full | RemoteRole::Room | RemoteRole::Guest
    )
}

/// True when `role` may clear a wall or toggle host guest-sketching settings (`Full` or `Room`).
#[must_use]
pub const fn role_may_clear_or_configure(role: RemoteRole) -> bool {
    role.runs_the_room()
}

/// True when `role` may draw or undo strokes on `surface_id` given `cfg`.
#[must_use]
pub fn role_may_sketch_surface(role: RemoteRole, cfg: &SketchConfig, surface_id: &str) -> bool {
    if role.runs_the_room() {
        return true;
    }
    role == RemoteRole::Guest && cfg.guest_may_sketch(surface_id)
}

fn json_reply(status: u16, body: String) -> ParsedWebRequest {
    ParsedWebRequest {
        status,
        mime: "application/json",
        body,
        commands: Vec::new(),
    }
}

/// Builds the JSON sketchpad snapshot tailored for `role`.
#[must_use]
pub fn sketch_wire_value(
    role: RemoteRole,
    cfg: &SketchConfig,
    surfaces: &[SketchSurfaceInfo],
    active_laser: &[SketchStroke],
    client_accent: Option<[u8; 3]>,
) -> Value {
    let surface_rows: Vec<Value> = surfaces
        .iter()
        .map(|s| {
            json!({
                "id": s.id,
                "name": s.name,
                "aspect": (s.aspect * 1000.0).round() / 1000.0,
                "stroke_count": s.stroke_count,
                "allowed": role_may_sketch_surface(role, cfg, &s.id),
                "items": s.items,
            })
        })
        .collect();
    let mut strokes: Vec<Value> = Vec::with_capacity(cfg.strokes.len() + active_laser.len());
    for s in cfg.strokes.iter().chain(active_laser.iter()) {
        if role_may_sketch_surface(role, cfg, &s.surface_id) {
            strokes.push(serde_json::to_value(s).unwrap_or(Value::Null));
        }
    }
    json!({
        "allow_guest_sketch": cfg.allow_guest_sketch,
        "allowed_surfaces": cfg.allowed_surfaces,
        "surfaces": surface_rows,
        "strokes": strokes,
        "palette": PROJECTOR_PALETTE,
        "can_clear": role_may_clear_or_configure(role),
        "can_configure": role_may_clear_or_configure(role),
        "client_accent": client_accent.unwrap_or(PROJECTOR_PALETTE[0]),
    })
}

/// The sketch view the editor builds once a frame for the owner ([`sketch_wire_value`] for
/// [`RemoteRole::Full`]) as `role` may see it. A link that runs the room sees it whole. A
/// guest's sees each wall without the wall items sitting on it (their labels are the Room
/// tab's, which a guest's link is not sent), and only the walls it may draw on: their names,
/// their strokes, and a list of allowed walls naming those and no other. The names of the
/// other walls are the Room tab's too (`surface_names`). No Clear or guest settings. Any other
/// link sees nothing.
#[must_use]
pub fn sketch_view_for_role(owner_view: &Value, cfg: &SketchConfig, role: RemoteRole) -> Value {
    if role.runs_the_room() {
        return owner_view.clone();
    }
    if !role_may_read_sketch(role) {
        return Value::Null;
    }
    let mut view = owner_view.clone();
    let Some(obj) = view.as_object_mut() else {
        return Value::Null;
    };
    let mut open_walls: Vec<Value> = Vec::new();
    if let Some(Value::Array(walls)) = obj.get_mut("surfaces") {
        walls.retain(|w| {
            w.get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| role_may_sketch_surface(role, cfg, id))
        });
        for wall in walls.iter_mut().filter_map(Value::as_object_mut) {
            wall.remove("items");
            wall.insert("allowed".into(), Value::Bool(true));
            if let Some(id) = wall.get("id") {
                open_walls.push(id.clone());
            }
        }
    }
    // The page reads an empty list as "every wall": only name walls when the owner did.
    let listed = obj
        .get("allowed_surfaces")
        .and_then(Value::as_array)
        .is_some_and(|l| !l.is_empty());
    let allowed_list = if listed { open_walls } else { Vec::new() };
    obj.insert("allowed_surfaces".into(), Value::Array(allowed_list));
    if let Some(Value::Array(strokes)) = obj.get_mut("strokes") {
        strokes.retain(|s| {
            s.get("surface_id")
                .and_then(Value::as_str)
                .is_some_and(|id| role_may_sketch_surface(role, cfg, id))
        });
    }
    obj.insert("can_clear".into(), Value::Bool(false));
    obj.insert("can_configure".into(), Value::Bool(false));
    view
}

fn parse_stroke_submit(
    role: RemoteRole,
    body: &str,
    cfg: &SketchConfig,
) -> (ParsedWebRequest, Option<SketchRouteAction>) {
    let parsed: StrokeBody = match serde_json::from_str(body) {
        Ok(b) => b,
        Err(e) => {
            return (
                json_reply(400, format!("{{\"error\":{:?}}}", e.to_string())),
                None,
            );
        }
    };
    let surface_id = parsed.surface.trim().to_string();
    if surface_id.is_empty() {
        return (
            json_reply(400, r#"{"error":"surface is required"}"#.into()),
            None,
        );
    }
    if !role_may_sketch_surface(role, cfg, &surface_id) {
        return (json_reply(403, FORBIDDEN.into()), None);
    }
    let clean_pts = decimate_stroke_points(
        &parsed.points,
        DEFAULT_DECIMATE_EPSILON,
        MAX_POINTS_PER_STROKE,
    );
    if clean_pts.is_empty() {
        return (
            json_reply(
                400,
                r#"{"error":"give at least one valid UV point"}"#.into(),
            ),
            None,
        );
    }
    let brush = match parsed.brush.as_deref() {
        Some(raw) => match SketchBrush::parse(raw) {
            Some(b) => b,
            None => {
                return (json_reply(400, r#"{"error":"unknown brush"}"#.into()), None);
            }
        },
        None => SketchBrush::LaserInk,
    };
    let thickness = match parsed.thickness.as_deref() {
        Some(raw) => match SketchThickness::parse(raw) {
            Some(t) => t,
            None => {
                return (
                    json_reply(400, r#"{"error":"unknown thickness"}"#.into()),
                    None,
                );
            }
        },
        None => SketchThickness::Medium,
    };
    let client_id = parsed.client_id.unwrap_or_default().trim().to_string();
    let color = parsed
        .color
        .unwrap_or_else(|| accent_color_for_client(&client_id, 0));
    let stroke_id = parsed
        .id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(next_stroke_id);
    let stroke = SketchStroke::new(
        stroke_id.clone(),
        surface_id,
        brush,
        thickness,
        color,
        clean_pts,
        client_id,
        0.0,
    );
    (
        json_reply(
            200,
            json!({ "ok": true, "stroke_id": stroke_id }).to_string(),
        ),
        Some(SketchRouteAction::DrawStroke { stroke }),
    )
}

fn parse_surface_action(
    role: RemoteRole,
    body: &str,
    cfg: &SketchConfig,
    require_host: bool,
) -> Result<String, ParsedWebRequest> {
    if require_host && !role_may_clear_or_configure(role) {
        return Err(json_reply(403, FORBIDDEN.into()));
    }
    let parsed: SurfaceBody = serde_json::from_str(body)
        .map_err(|e| json_reply(400, format!("{{\"error\":{:?}}}", e.to_string())))?;
    let surface_id = parsed.surface.trim().to_string();
    if surface_id.is_empty() {
        return Err(json_reply(400, r#"{"error":"surface is required"}"#.into()));
    }
    if !require_host && !role_may_sketch_surface(role, cfg, &surface_id) {
        return Err(json_reply(403, FORBIDDEN.into()));
    }
    Ok(surface_id)
}

/// Parses sketchpad HTTP routes (`GET /api/sketch`, `POST /api/sketch/stroke`,
/// `POST /api/sketch/undo`, `POST /api/sketch/clear`, `POST /api/sketch/guest`) into an
/// HTTP response and optional [`SketchRouteAction`].
#[must_use]
pub fn handle_sketch_json_route(
    role: RemoteRole,
    method: &str,
    path: &str,
    body: &str,
    cfg: &SketchConfig,
    wire_snapshot: Option<&Value>,
) -> (ParsedWebRequest, Option<SketchRouteAction>) {
    match (method, path) {
        ("GET", "/api/sketch") => {
            if !role_may_read_sketch(role) {
                return (json_reply(403, FORBIDDEN.into()), None);
            }
            let text = wire_snapshot
                .map_or_else(
                    || sketch_wire_value(role, cfg, &[], &[], None),
                    |owners| sketch_view_for_role(owners, cfg, role),
                )
                .to_string();
            (json_reply(200, text), None)
        }
        ("POST", "/api/sketch/stroke") => parse_stroke_submit(role, body, cfg),
        ("POST", "/api/sketch/undo") => match parse_surface_action(role, body, cfg, false) {
            Ok(surface_id) => (
                json_reply(200, r#"{"ok":true}"#.into()),
                Some(SketchRouteAction::UndoStroke { surface_id }),
            ),
            Err(resp) => (resp, None),
        },
        ("POST", "/api/sketch/clear") => match parse_surface_action(role, body, cfg, true) {
            Ok(surface_id) => (
                json_reply(200, r#"{"ok":true}"#.into()),
                Some(SketchRouteAction::ClearWall { surface_id }),
            ),
            Err(resp) => (resp, None),
        },
        ("POST", "/api/sketch/guest") => {
            if !role_may_clear_or_configure(role) {
                return (json_reply(403, FORBIDDEN.into()), None);
            }
            match serde_json::from_str::<GuestAccessBody>(body) {
                Ok(b) => (
                    json_reply(200, r#"{"ok":true}"#.into()),
                    Some(SketchRouteAction::SetGuestAccess {
                        allow_guest_sketch: b.allow_guest_sketch,
                        allowed_surfaces: b.allowed_surfaces,
                    }),
                ),
                Err(e) => (
                    json_reply(400, format!("{{\"error\":{:?}}}", e.to_string())),
                    None,
                ),
            }
        }
        _ => (
            json_reply(404, r#"{"error":"unknown sketch route"}"#.into()),
            None,
        ),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn guest_permissions_and_role_gating_work_across_all_routes() {
        let mut cfg = SketchConfig::default();
        let stroke_body = r#"{"surface":"wall-a","brush":"laser_ink","thickness":"fine","points":[[0.1,0.2],[0.9,0.8]],"client_id":"g1"}"#;

        // Guest blocked when allow_guest_sketch is false.
        let (resp, act) = handle_sketch_json_route(
            RemoteRole::Guest,
            "POST",
            "/api/sketch/stroke",
            stroke_body,
            &cfg,
            None,
        );
        assert_eq!(resp.status, 403);
        assert!(act.is_none());

        // Show & Game always blocked.
        let (show_resp, _) = handle_sketch_json_route(
            RemoteRole::Show,
            "POST",
            "/api/sketch/stroke",
            stroke_body,
            &cfg,
            None,
        );
        assert_eq!(show_resp.status, 403);

        // Enable guest sketch for wall-a only.
        cfg.allow_guest_sketch = true;
        cfg.allowed_surfaces = vec!["wall-a".into()];
        let (ok_resp, ok_act) = handle_sketch_json_route(
            RemoteRole::Guest,
            "POST",
            "/api/sketch/stroke",
            stroke_body,
            &cfg,
            None,
        );
        assert_eq!(ok_resp.status, 200);
        assert!(matches!(ok_act, Some(SketchRouteAction::DrawStroke { .. })));

        // Guest still cannot clear or toggle host guest settings.
        let (clear_resp, _) = handle_sketch_json_route(
            RemoteRole::Guest,
            "POST",
            "/api/sketch/clear",
            r#"{"surface":"wall-a"}"#,
            &cfg,
            None,
        );
        assert_eq!(clear_resp.status, 403);

        // Room/Full can configure guest access and clear walls.
        let (cfg_resp, cfg_act) = handle_sketch_json_route(
            RemoteRole::Room,
            "POST",
            "/api/sketch/guest",
            r#"{"allow_guest_sketch":true,"allowed_surfaces":["wall-a"]}"#,
            &cfg,
            None,
        );
        assert_eq!(cfg_resp.status, 200);
        assert!(matches!(
            cfg_act,
            Some(SketchRouteAction::SetGuestAccess {
                allow_guest_sketch: true,
                ..
            })
        ));
    }

    #[test]
    fn each_link_reads_the_owners_sketch_view_as_its_role_may_see_it() {
        let cfg = SketchConfig {
            allow_guest_sketch: true,
            allowed_surfaces: vec!["wall-a".into()],
            strokes: Vec::new(),
        };
        let walls = ["wall-a", "wall-b"].map(|id| SketchSurfaceInfo {
            id: id.into(),
            name: id.into(),
            aspect: 1.5,
            stroke_count: 1,
            items: vec![SketchSurfaceItemPreview {
                id: format!("{id}-clock"),
                label: "Grandma's clock".into(),
                kind: "piece".into(),
                zone: None,
            }],
        });
        let laser = ["wall-a", "wall-b"].map(|wall| {
            SketchStroke::new(
                format!("on-{wall}"),
                wall,
                SketchBrush::LaserInk,
                SketchThickness::Fine,
                PROJECTOR_PALETTE[0],
                vec![[0.1, 0.1], [0.9, 0.9]],
                "",
                1.0,
            )
        });
        let owners = sketch_wire_value(RemoteRole::Full, &cfg, &walls, &laser, None);
        let read = |role| {
            handle_sketch_json_route(role, "GET", "/api/sketch", "", &cfg, Some(&owners))
                .0
                .body
        };
        for role in [RemoteRole::Full, RemoteRole::Room] {
            assert_eq!(read(role), owners.to_string());
        }
        let guest = read(RemoteRole::Guest);
        assert!(!guest.contains("Grandma"), "{guest}");
        assert!(guest.contains("on-wall-a") && !guest.contains("on-wall-b"));
        let v: Value = serde_json::from_str(&guest).unwrap();
        assert_eq!(v["can_clear"], false);
        assert_eq!(v["surfaces"][0]["allowed"], true);
        assert_eq!(
            v["surfaces"].as_array().unwrap().len(),
            1,
            "only the open wall"
        );
        assert!(!guest.contains("wall-b"), "no other wall is named: {guest}");
        assert_eq!(v["allowed_surfaces"], serde_json::json!(["wall-a"]));
        assert_eq!(
            sketch_view_for_role(&owners, &cfg, RemoteRole::Show),
            Value::Null
        );
        assert_eq!(
            sketch_view_for_role(&Value::Bool(true), &cfg, RemoteRole::Guest),
            Value::Null
        );
    }

    #[test]
    fn stroke_submit_clamps_and_decimates_rapid_points() {
        let cfg = SketchConfig::default();
        let pts: Vec<[f64; 2]> = (0..300)
            .map(|i| {
                let t = f64::from(i) / 299.0;
                [t * 1.4 - 0.2, 0.5 + 0.3 * (t * 20.0).sin()]
            })
            .collect();
        let body = json!({
            "surface": "wall-a",
            "brush": "keep_sketch",
            "thickness": "marker",
            "points": pts,
            "client_id": "phone-1"
        })
        .to_string();
        let (resp, act) = handle_sketch_json_route(
            RemoteRole::Full,
            "POST",
            "/api/sketch/stroke",
            &body,
            &cfg,
            None,
        );
        assert_eq!(resp.status, 200);
        let Some(SketchRouteAction::DrawStroke { stroke }) = act else {
            panic!("expected DrawStroke");
        };
        assert_eq!(stroke.brush, SketchBrush::KeepSketch);
        assert_eq!(stroke.thickness, SketchThickness::Marker);
        assert!(stroke.points.len() <= MAX_POINTS_PER_STROKE);
        for p in &stroke.points {
            assert!((0.0..=1.0).contains(&p[0]));
            assert!((0.0..=1.0).contains(&p[1]));
        }
    }
}
