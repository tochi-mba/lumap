//! Companion MCP kit export, outline geometry helpers, shadow-mask sampling, and unit tests
//! split from `companion_runtime.rs` to keep every source module compact.

use lumap_core::companion::PROTOCOL_VERSION;
use lumap_core::geom::Vec2;
use serde_json::{json, Value};

/// Stands in for the remote's token in exported files, which may be shared: the person pastes
/// their own from the companion studio.
pub const TOKEN_PLACEHOLDER: &str = "PASTE_YOUR_LUMAP_TOKEN";

/// The MCP half of the SDK export: every MCP tool with its input schema, worked avatar rigs, and
/// the Claude Desktop and Cursor set-up files (with `TOKEN_PLACEHOLDER` for the token).
#[must_use]
pub fn mcp_kit_files(api_base: &str) -> Vec<(&'static str, String)> {
    use lumap_control::mcp::McpProfile;
    use lumap_control::mcp_config::{client_config, McpClient};
    use lumap_core::companion::{AvatarRig, LayeredRig, SpriteSheetRig};
    let pretty = |v: &Value| serde_json::to_string_pretty(v).unwrap_or_else(|_| "{}".into());
    let rigs = json!({
        "protocol": PROTOCOL_VERSION,
        "how": "POST one as {\"rig\": ...} to /api/companion/avatar_rig, or call the MCP tool companion_avatar_rig.",
        "sprite_sheet": AvatarRig::SpriteSheet(SpriteSheetRig {
            path: "C:/faces/nova_sheet.png".into(),
            ..SpriteSheetRig::default()
        }),
        "layered": AvatarRig::Layered(LayeredRig {
            base_path: "C:/faces/nova_base.png".into(),
            eyes_open_path: "C:/faces/nova_eyes_open.png".into(),
            eyes_closed_path: "C:/faces/nova_eyes_closed.png".into(),
            mouth_closed_path: "C:/faces/nova_mouth_closed.png".into(),
            mouth_open_path: "C:/faces/nova_mouth_open.png".into(),
            ..LayeredRig::default()
        }),
    });
    let exe = std::env::current_exe()
        .ok()
        .map_or_else(|| "lumap".to_string(), |p| p.display().to_string());
    vec![
        (
            "mcp_tools.json",
            pretty(&json!({
                "protocol": PROTOCOL_VERSION,
                "endpoint": format!("{}/api/companion/mcp", api_base.trim_end_matches('/')),
                "tools": lumap_control::mcp::tool_definitions(),
            })),
        ),
        ("avatar_rig_examples.json", pretty(&rigs)),
        (
            "claude_desktop_config.json",
            client_config(
                McpClient::ClaudeDesktop,
                api_base,
                TOKEN_PLACEHOLDER,
                McpProfile::Companion,
                &exe,
            ),
        ),
        (
            "cursor_mcp.json",
            client_config(
                McpClient::Cursor,
                api_base,
                TOKEN_PLACEHOLDER,
                McpProfile::Companion,
                &exe,
            ),
        ),
    ]
}

pub(crate) fn norm_outline_rect(pts: &[Vec2]) -> Option<[f32; 4]> {
    if pts.is_empty() {
        return None;
    }
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for p in pts {
        min_x = min_x.min(p.x as f32);
        min_y = min_y.min(p.y as f32);
        max_x = max_x.max(p.x as f32);
        max_y = max_y.max(p.y as f32);
    }
    Some([
        min_x.clamp(0.0, 1.0),
        min_y.clamp(0.0, 1.0),
        (max_x - min_x).clamp(0.02, 1.0),
        (max_y - min_y).clamp(0.02, 1.0),
    ])
}

pub fn surface_norm_rect(surface: &lumap_core::project::Surface) -> Option<[f32; 4]> {
    norm_outline_rect(&surface.warp.points())
}

const OUTLINE_STEPS: usize = 8;

/// A surface's true outline in normalised projector space: a quad's four corners, or points
/// round a Bezier mesh's edge, with its bounding rectangle.
pub(crate) fn surface_shape(
    surface: &lumap_core::project::Surface,
) -> lumap_core::companion::SurfaceShape {
    use lumap_core::warp::WarpKind;
    let edge: Vec<Vec2> = match &surface.warp {
        WarpKind::Quad(q) => q.corners.to_vec(),
        WarpKind::Bezier(_) => {
            let n = OUTLINE_STEPS;
            let t = |i: usize| i as f64 / n as f64;
            let uvs = (0..n)
                .map(|i| Vec2::new(t(i), 0.0))
                .chain((0..n).map(|i| Vec2::new(1.0, t(i))))
                .chain((0..n).map(|i| Vec2::new(1.0 - t(i), 1.0)))
                .chain((0..n).map(|i| Vec2::new(0.0, 1.0 - t(i))));
            uvs.map(|uv| surface.warp.uv_to_output(uv)).collect()
        }
    };
    let finite: Vec<Vec2> = edge
        .into_iter()
        .filter(|p| p.x.is_finite() && p.y.is_finite())
        .collect();
    lumap_core::companion::SurfaceShape {
        id: surface.id.clone(),
        bounds: norm_outline_rect(&finite)
            .or_else(|| surface_norm_rect(surface))
            .unwrap_or([0.0, 0.0, 1.0, 1.0]),
        outline: finite.iter().map(|p| [p.x as f32, p.y as f32]).collect(),
    }
}

pub fn clean_f32(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback
    }
}

pub fn analyze_shadow_mask(
    mask: &lumap_vision::Gray,
    eye: &crate::scan::eyes::Eye<'_>,
    seen_size: (u32, u32),
    comp_pos: [f32; 2],
    comp_size: [f32; 2],
) -> (Option<[f32; 2]>, bool) {
    if mask.width == 0 || mask.height == 0 {
        return (None, false);
    }
    let sx_scale = f64::from(seen_size.0.max(mask.width)) / f64::from(mask.width.max(1));
    let sy_scale = f64::from(seen_size.1.max(mask.height)) / f64::from(mask.height.max(1));
    let stride = (mask.width.min(mask.height) / 32).max(1);
    let hw = comp_size[0] * 0.5;
    let hh = comp_size[1] * 0.5;
    let (mut sum_x, mut sum_y, mut count) = (0.0_f64, 0.0_f64, 0usize);
    let mut overlaps = false;
    let mut y = 0_u32;
    while y < mask.height {
        let mut x = 0_u32;
        while x < mask.width {
            if mask.get(x, y) > 0 {
                let pt = Vec2::new(
                    (f64::from(x) + 0.5) * sx_scale,
                    (f64::from(y) + 0.5) * sy_scale,
                );
                if let Some(n) = eye.see(pt, seen_size) {
                    if (0.0..=1.0).contains(&n.x) && (0.0..=1.0).contains(&n.y) {
                        sum_x += n.x;
                        sum_y += n.y;
                        count += 1;
                        if (n.x as f32 - comp_pos[0]).abs() <= hw
                            && (n.y as f32 - comp_pos[1]).abs() <= hh
                        {
                            overlaps = true;
                        }
                    }
                }
            }
            x += stride;
        }
        y += stride;
    }
    let centroid =
        (count >= 3).then(|| [(sum_x / count as f64) as f32, (sum_y / count as f64) as f32]);
    (centroid, overlaps)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::super::Editor;
    use super::*;

    #[test]
    fn blocking_a_diamond_surface_keeps_out_the_diamond_not_its_box() {
        use lumap_core::companion::{CellState, DeadZoneReason, SafeMap, SurfaceShape};
        use lumap_core::warp::{Quad, WarpKind};
        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        let id = e.project.surfaces[0].id.clone();
        e.project.surfaces[0].warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.5, 0.0),
                Vec2::new(1.0, 0.5),
                Vec2::new(0.5, 1.0),
                Vec2::new(0.0, 0.5),
            ],
        });
        assert!(e.companion_block_surface(&id, DeadZoneReason::UserBlocked));
        let zone = e.project.companion.dead_zones.last().unwrap().clone();
        assert_eq!(zone.outline.len(), 4);
        assert!(zone.contains(0.5, 0.5));
        assert!(!zone.contains(0.05, 0.05));
        let wall = SurfaceShape::rect("wall", [0.0, 0.0, 1.0, 1.0]);
        let map = SafeMap::build_shapes(&e.project.companion, &[wall], None, None, &[]);
        assert_eq!(map.cell_at(0.05, 0.05), CellState::Clear);
        assert_eq!(map.cell_at(0.5, 0.5), CellState::UserDeadZone);
    }

    #[test]
    fn mcp_kit_lists_every_tool_rigs_and_client_files_without_the_token() {
        let files = mcp_kit_files("http://192.168.1.5:8080/");
        let get = |name: &str| {
            files
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, c)| c.clone())
                .unwrap()
        };
        let tools: Value = serde_json::from_str(&get("mcp_tools.json")).unwrap();
        assert_eq!(
            tools["endpoint"],
            "http://192.168.1.5:8080/api/companion/mcp"
        );
        let names: Vec<&str> = tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        for wanted in [
            "companion_say",
            "companion_avatar_rig",
            "companion_dead_zones",
        ] {
            assert!(names.contains(&wanted), "{wanted} missing");
        }
        let rigs: Value = serde_json::from_str(&get("avatar_rig_examples.json")).unwrap();
        assert_eq!(rigs["sprite_sheet"]["kind"], "sprite_sheet");
        assert_eq!(rigs["layered"]["kind"], "layered");
        assert!(get("claude_desktop_config.json").contains(TOKEN_PLACEHOLDER));
        assert!(get("cursor_mcp.json").contains(&format!("token={TOKEN_PLACEHOLDER}")));
    }
}
