//! The companion's set-up tools over MCP (its face, animated rig, vision, surfaces and dead
//! zones: the same commands as the `POST /api/companion/*` routes), and the client set-up text
//! the companion studio copies for Claude Desktop and Cursor.

use crate::mcp_tools::McpProfile;
use crate::web::RemoteCommand;
use serde_json::{json, Value};

/// Each set-up tool and the HTTP route whose body it takes.
const ROUTES: [(&str, &str); 5] = [
    ("companion_avatar", "/api/companion/avatar"),
    ("companion_avatar_rig", "/api/companion/avatar_rig"),
    ("companion_vision", "/api/companion/vision"),
    ("companion_surfaces", "/api/companion/surfaces"),
    ("companion_dead_zones", "/api/companion/dead_zones"),
];

/// The set-up tools' manifest entries.
#[must_use]
pub fn config_tool_definitions() -> Vec<Value> {
    let rect =
        json!({ "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4 });
    let names = json!({ "type": "array", "items": { "type": "string" } });
    vec![
        json!({
            "name": "companion_avatar",
            "description": "Set the companion's face to a PNG or JPEG on the lumap computer (an empty path goes back to the drawn face).",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": { "path": { "type": "string" } }
            }
        }),
        json!({
            "name": "companion_avatar_rig",
            "description": "Animate the face: rig {kind: sprite_sheet, path, cols, rows, blink_interval, talk_fps, head_bob} (columns idle, blink, talk-mid, talk-open; one row per mood) or {kind: layered, base_path, eyes_open_path, eyes_closed_path, mouth_closed_path, mouth_open_path, ...}; clear: true goes back to the still face.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "rig": {
                        "type": "object",
                        "required": ["kind"],
                        "properties": {
                            "kind": { "type": "string", "enum": ["sprite_sheet", "layered"] },
                            "path": { "type": "string" },
                            "cols": { "type": "integer", "minimum": 1 },
                            "rows": { "type": "integer", "minimum": 1 },
                            "base_path": { "type": "string" },
                            "eyes_open_path": { "type": "string" },
                            "eyes_closed_path": { "type": "string" },
                            "mouth_closed_path": { "type": "string" },
                            "mouth_open_path": { "type": "string" },
                            "blink_interval": { "type": "number" },
                            "talk_fps": { "type": "number" },
                            "head_bob": { "type": "number", "minimum": 0.0, "maximum": 0.15 }
                        }
                    },
                    "clear": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "companion_vision",
            "description": "Change what companion_view shows: enabled, mode (simulated_wall, clean_projector, live_camera, split_compare), simulate_blur, simulate_shadows, simulate_washout, mask_blurry_zones, mask_shadow_zones, mask_user_dead_zones, mask_unmapped_areas, include_self, annotate_surfaces, annotate_dead_zones, annotate_safe_spots, width, height. Fields left out stay as they are.",
            "inputSchema": { "type": "object", "properties": {
                "enabled": { "type": "boolean" },
                "mode": { "type": "string", "enum": ["simulated_wall", "clean_projector", "live_camera", "split_compare"] },
                "mask_blurry_zones": { "type": "boolean" },
                "mask_shadow_zones": { "type": "boolean" },
                "include_self": { "type": "boolean" },
                "annotate_surfaces": { "type": "boolean" },
                "annotate_dead_zones": { "type": "boolean" },
                "width": { "type": "integer" },
                "height": { "type": "integer" }
            } }
        }),
        json!({
            "name": "companion_surfaces",
            "description": "Which mapped surfaces the companion may stand on: allow (only these), block (never these), or clear: true for all of them.",
            "inputSchema": { "type": "object", "properties": {
                "allow": names, "block": names, "clear": { "type": "boolean" }
            } }
        }),
        json!({
            "name": "companion_dead_zones",
            "description": "Keep the companion out of a place: add {label, rect [x, y, w, h] in 0..1, reason (user_blocked, window, private, too_blurry, shadow, clutter)}, remove {remove: id} or clear: true.",
            "inputSchema": { "type": "object", "properties": {
                "label": { "type": "string" },
                "rect": rect,
                "reason": { "type": "string" },
                "remove": { "type": "string" },
                "clear": { "type": "boolean" }
            } }
        }),
    ]
}

/// The names of the set-up tools.
#[must_use]
pub fn config_tool_names() -> Vec<&'static str> {
    ROUTES.iter().map(|(name, _)| *name).collect()
}

/// Answers a set-up tool call: `None` when `name` is not one of them.
#[must_use]
pub fn call_config_tool(
    name: &str,
    args: &Value,
) -> Option<Result<(Value, Vec<RemoteCommand>), String>> {
    let (_, route) = ROUTES.iter().find(|(n, _)| *n == name)?;
    let body = if args.is_null() {
        "{}".to_string()
    } else {
        args.to_string()
    };
    Some(
        crate::web::parse_companion_command(route, &body)
            .map(|cmd| {
                let text = json!({ "ok": true, "tool": name }).to_string();
                (
                    json!({ "content": [{ "type": "text", "text": text }] }),
                    vec![RemoteCommand::Companion(cmd)],
                )
            })
            .map_err(|why| format!("{name}: {why}")),
    )
}

/// An MCP client whose set-up text the studio copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpClient {
    /// Claude Desktop (`claude_desktop_config.json`): runs `lumap mcp-companion` over stdio.
    ClaudeDesktop,
    /// Cursor (`.cursor/mcp.json`): talks to the HTTP endpoint directly.
    Cursor,
}

impl McpClient {
    /// Both clients, in the studio's order.
    pub const ALL: [Self; 2] = [Self::ClaudeDesktop, Self::Cursor];

    /// Name on the copy button.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ClaudeDesktop => "Claude Desktop",
            Self::Cursor => "Cursor",
        }
    }

    /// The file the copied text goes in.
    #[must_use]
    pub const fn file(self) -> &'static str {
        match self {
            Self::ClaudeDesktop => "claude_desktop_config.json",
            Self::Cursor => ".cursor/mcp.json",
        }
    }
}

/// The `mcpServers` text for `client` to reach the companion at `base_url` (such as
/// `http://192.168.1.5:8080`) with `token`, offering the tools of `profile`. `exe` is the lumap
/// program Claude Desktop runs as the stdio bridge.
#[must_use]
pub fn client_config(
    client: McpClient,
    base_url: &str,
    token: &str,
    profile: McpProfile,
    exe: &str,
) -> String {
    let base = base_url.trim().trim_end_matches('/');
    let server = match client {
        McpClient::ClaudeDesktop => json!({
            "command": exe,
            "args": [
                "mcp-companion",
                "--remote", base.trim_start_matches("http://"),
                "--profile", profile.as_str(),
            ],
            "env": {
                "LUMAP_REMOTE_TOKEN": token,
            },
        }),
        McpClient::Cursor => {
            let profile_q = if profile == McpProfile::Companion {
                String::new()
            } else {
                format!("?profile={}", profile.as_str())
            };
            json!({
                "url": format!("{base}/api/companion/mcp{profile_q}"),
                "headers": {
                    "Authorization": format!("Bearer {token}"),
                },
            })
        }
    };
    let doc = json!({ "mcpServers": { "lumap": server } });
    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".into())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::companion::{AvatarRig, CompanionCommand, DeadZoneReason};

    fn command(name: &str, args: &Value) -> CompanionCommand {
        let (res, cmds) = call_config_tool(name, args).unwrap().unwrap();
        assert!(res["content"][0]["text"].as_str().unwrap().contains(name));
        match cmds.into_iter().next().unwrap() {
            RemoteCommand::Companion(c) => c,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn setup_tools_turn_into_companion_commands() {
        assert_eq!(config_tool_definitions().len(), config_tool_names().len());
        assert!(call_config_tool("companion_say", &json!({})).is_none());

        assert_eq!(
            command("companion_avatar", &json!({"path": "face.png"})),
            CompanionCommand::SetAvatar("face.png".into())
        );
        let CompanionCommand::SetAvatarRig(Some(AvatarRig::SpriteSheet(sheet))) = command(
            "companion_avatar_rig",
            &json!({"rig": {"kind": "sprite_sheet", "path": "sheet.png", "cols": 4, "rows": 7}}),
        ) else {
            panic!("expected a sprite sheet rig")
        };
        assert_eq!(
            (sheet.path.as_str(), sheet.cols, sheet.rows),
            ("sheet.png", 4, 7)
        );
        assert_eq!(
            command("companion_avatar_rig", &json!({"clear": true})),
            CompanionCommand::SetAvatarRig(None)
        );
        let CompanionCommand::SetVision(patch) =
            command("companion_vision", &json!({"mask_blurry_zones": true}))
        else {
            panic!("expected a vision patch")
        };
        assert_eq!(patch.mask_blurry_zones, Some(true));
        assert_eq!(
            command("companion_surfaces", &json!({"block": ["door"]})),
            CompanionCommand::SetSurfacePolicy {
                allow: None,
                block: Some(vec!["door".into()]),
                clear: false
            }
        );
        assert_eq!(
            command(
                "companion_dead_zones",
                &json!({"label": "Window", "rect": [0.1, 0.1, 0.2, 0.3], "reason": "window"})
            ),
            CompanionCommand::AddDeadZone {
                label: "Window".into(),
                rect: [0.1, 0.1, 0.2, 0.3],
                reason: DeadZoneReason::Window
            }
        );
        assert_eq!(
            command("companion_dead_zones", &json!({"clear": true})),
            CompanionCommand::ClearDeadZones
        );
        // A bad rectangle is an error naming the tool, and queues nothing.
        let err = call_config_tool("companion_dead_zones", &json!({"rect": [0, 0, 0, 1]}))
            .unwrap()
            .unwrap_err();
        assert!(err.starts_with("companion_dead_zones"));
        assert!(call_config_tool("companion_avatar", &Value::Null)
            .unwrap()
            .is_ok());
    }

    #[test]
    fn client_configs_reach_the_running_remote() {
        let claude = client_config(
            McpClient::ClaudeDesktop,
            "http://192.168.1.5:8080/",
            "tok",
            McpProfile::Show,
            "C:/lumap/lumap.exe",
        );
        let v: Value = serde_json::from_str(&claude).unwrap();
        let server = &v["mcpServers"]["lumap"];
        assert_eq!(server["command"], "C:/lumap/lumap.exe");
        assert_eq!(
            server["args"],
            json!([
                "mcp-companion",
                "--remote",
                "192.168.1.5:8080",
                "--profile",
                "show"
            ])
        );
        assert_eq!(server["env"]["LUMAP_REMOTE_TOKEN"], "tok");
        assert!(!claude.contains("--token"));
        let cursor = client_config(
            McpClient::Cursor,
            "http://192.168.1.5:8080",
            "tok",
            McpProfile::Companion,
            "lumap",
        );
        let v: Value = serde_json::from_str(&cursor).unwrap();
        assert_eq!(
            v["mcpServers"]["lumap"]["url"],
            "http://192.168.1.5:8080/api/companion/mcp"
        );
        assert_eq!(
            v["mcpServers"]["lumap"]["headers"]["Authorization"],
            "Bearer tok"
        );
        assert!(!cursor.contains("?token="));
        let studio = client_config(
            McpClient::Cursor,
            "http://h:1",
            "t",
            McpProfile::Studio,
            "x",
        );
        assert!(studio.contains("?profile=studio") && !studio.contains("?token="));
        for c in McpClient::ALL {
            assert!(!c.label().is_empty() && c.file().contains("json"));
        }
    }
}
