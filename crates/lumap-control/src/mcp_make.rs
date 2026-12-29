//! MCP `make` tool for the AI Companion: validates a structured recipe in the shared
//! [`lumap_core::made::MadeThing`] shape, refuses raw code or shaders unless explicitly allowed,
//! refuses unsafe flashing parameters, suggests only during a live show, and otherwise shows it
//! as a try card asking `"Keep it?"` without modifying the Library or live show.

use crate::mcp_tools::McpProfile;
use crate::web::{RemoteCommand, RemoteState};
use lumap_core::companion::CompanionCommand;
use lumap_core::made::{MadeKind, MadeThing, MAX_NAME};
use lumap_core::params::ParamValue;
use lumap_core::project::PHOTOSAFE_FLASHES_PER_SECOND;
use serde_json::{json, Value};

/// Canonical MCP tool name for asking the companion to make a look, room effect, or mask.
pub const MAKE_TOOL: &str = "make";
/// Maximum serialised recipe size (bytes) accepted from an AI caller.
pub const MAX_RECIPE_BYTES: usize = 16 * 1024;
/// Keys treated as raw code / executable content and refused unless `allow_write_shaders` is on.
const RAW_CODE_KEYS: [&str; 8] = [
    "shader", "wgsl", "glsl", "script", "code", "command", "shell", "exec",
];

/// Tool manifest entry advertised by `tools/list` when building MCP tools.
#[must_use]
pub fn tool_definition() -> Value {
    json!({
        "name": MAKE_TOOL,
        "description": "Ask the companion to make a look, room effect, or mask from a structured recipe. Refused on the Companion-only profile or when May make looks and effects for me is off. Raw code and shaders are refused unless May write shaders is on. Shows as a try asking 'Keep it?' and never saves to the Library or changes a live show without a yes from a person in the room.",
        "inputSchema": {
            "type": "object",
            "required": ["kind", "name", "recipe"],
            "properties": {
                "kind": { "type": "string", "enum": ["look", "room_effect", "mask"] },
                "name": { "type": "string", "minLength": 1, "maxLength": MAX_NAME },
                "line": { "type": "string" },
                "recipe": { "type": "object" },
                "shader": { "type": "string" }
            }
        }
    })
}

/// Handles an MCP `make` call and wraps the result as an [`crate::mcp::McpOutcome`].
#[must_use]
pub fn handle_outcome(
    id_val: &Value,
    args: &Value,
    state: &RemoteState,
    profile: McpProfile,
) -> crate::mcp::McpOutcome {
    match handle(args, state, profile) {
        Ok((result, commands)) => crate::mcp::McpOutcome {
            status: 200,
            response: Some(json!({ "jsonrpc": "2.0", "id": id_val, "result": result })),
            commands,
            preview: None,
            bus: None,
        },
        Err(why) => crate::mcp::McpOutcome {
            status: 200,
            response: Some(json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": { "isError": true, "content": [{ "type": "text", "text": why }] }
            })),
            commands: Vec::new(),
            preview: None,
            bus: None,
        },
    }
}

/// Validates and handles an MCP `make` tool invocation.
///
/// Returns `(mcp_result, queued_commands)`. Refused calls always return `Err(plain_words)` and
/// never queue any command.
pub fn handle(
    args: &Value,
    state: &RemoteState,
    profile: McpProfile,
) -> Result<(Value, Vec<RemoteCommand>), String> {
    if profile == McpProfile::Companion {
        return Err(
            "Making things is turned off for the Companion-only profile. Choose Companion and \
             show or Everything, and turn on May make looks and effects for me."
                .to_string(),
        );
    }
    let allow_make = companion_flag(state, "allow_make_things");
    if !allow_make {
        return Err(
            "Turn on May make looks and effects for me in the companion's settings before asking \
             it to make something."
                .to_string(),
        );
    }
    let allow_shaders = companion_flag(state, "allow_write_shaders");
    let thing = validate_request(args, allow_shaders)?;
    let summary = json!({
        "id": thing.id,
        "name": thing.name,
        "kind": thing.kind.name(),
        "line": thing.line,
        "made_by": "companion",
        "recipe": args.get("recipe").cloned().unwrap_or_else(|| json!({})),
    });

    if is_live_show(state) {
        let answer = json!({
            "status": "suggested",
            "keep_prompt": "Keep it?",
            "message": "Live show is running: suggested only, nothing was put on the wall.",
            "thing": summary,
        });
        return Ok((text_result(&answer), Vec::new()));
    }

    let body = if thing.line.is_empty() {
        format!(
            "I made a {} called \"{}\". Keep it?",
            thing.kind.name(),
            thing.name
        )
    } else {
        format!("I made \"{}\": {}. Keep it?", thing.name, thing.line)
    };
    let card = RemoteCommand::Companion(CompanionCommand::Card {
        title: format!("Try: {}", thing.name),
        body,
        bullets: vec![
            format!("Kind: {}", thing.kind.name()),
            "Shown as a try only. Nothing is saved until you say yes.".to_string(),
        ],
        progress: None,
        clear: false,
    });
    let answer = json!({
        "status": "try",
        "keep_prompt": "Keep it?",
        "saved": false,
        "made_by": "companion",
        "message": format!("Showing \"{}\" as a try. Keep it?", thing.name),
        "thing": summary,
    });
    Ok((text_result(&answer), vec![card]))
}

fn validate_request(args: &Value, allow_shaders: bool) -> Result<MadeThing, String> {
    let raw_kind = args
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| "Choose kind: look, room_effect, or mask.".to_string())?;
    let kind = match raw_kind.trim().to_ascii_lowercase().as_str() {
        "look" => MadeKind::Look,
        "room_effect" => MadeKind::RoomEffect,
        "mask" => MadeKind::Mask,
        _ => {
            return Err(format!(
                "The companion can make a look, room_effect, or mask (got {raw_kind:?})."
            ));
        }
    };
    let name = args
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(format!(
            "Give it a name between 1 and {MAX_NAME} characters."
        ));
    }
    let line = args
        .get("line")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    let recipe = args
        .get("recipe")
        .and_then(Value::as_object)
        .ok_or_else(|| "Include a recipe object describing what to make.".to_string())?;
    if recipe.is_empty() {
        return Err("The recipe is empty: include blocks, a preset, or settings.".to_string());
    }
    let serialized =
        serde_json::to_string(recipe).map_err(|e| format!("Could not read the recipe: {e}."))?;
    if serialized.len() > MAX_RECIPE_BYTES {
        return Err("That recipe is too large. Keep it under 16 KB.".to_string());
    }
    let has_shader_arg = args
        .get("shader")
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty());
    if has_shader_arg && !allow_shaders {
        return Err(
            "Raw shaders are turned off. Turn on May write shaders or send a block recipe instead."
                .to_string(),
        );
    }
    let recipe_val = Value::Object(recipe.clone());
    check_recipe_safety(&recipe_val, allow_shaders)?;

    let id = lumap_core::tile_remix::slug_id(name);
    let safe_name = serde_json::to_string(name).unwrap_or_else(|_| "\"\"".to_string());
    let safe_line = serde_json::to_string(&line).unwrap_or_else(|_| "\"\"".to_string());
    let toml_text = format!(
        "form = {}\nid = \"{id}\"\nname = {safe_name}\nkind = \"{}\"\nline = {safe_line}\n\
         version = 1\nmaker = \"companion\"\n",
        lumap_core::made::FORM_VERSION,
        kind.name()
    );
    let thing =
        MadeThing::from_toml(&toml_text).map_err(|e| format!("Could not make that: {e}"))?;
    Ok(thing)
}

fn check_recipe_safety(value: &Value, allow_shaders: bool) -> Result<(), String> {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let lower = k.to_ascii_lowercase();
                if !allow_shaders && RAW_CODE_KEYS.contains(&lower.as_str()) {
                    return Err(format!(
                        "Raw code key {k:?} is not allowed unless May write shaders is turned on."
                    ));
                }
                if lower == "flash_hz" || lower == "flashes_per_second" {
                    let Some(hz) = v.as_f64() else {
                        return Err(format!("{k} must be a number."));
                    };
                    if !hz.is_finite() || hz < 0.0 || hz > f64::from(PHOTOSAFE_FLASHES_PER_SECOND) {
                        return Err(format!(
                            "Refused unsafe flash rate ({hz} Hz). Keep it at or below \
                             {PHOTOSAFE_FLASHES_PER_SECOND} flashes a second."
                        ));
                    }
                }
                check_recipe_safety(v, allow_shaders)?;
            }
            Ok(())
        }
        Value::Array(items) => {
            for item in items {
                check_recipe_safety(item, allow_shaders)?;
            }
            Ok(())
        }
        Value::Number(n) => {
            if n.as_f64().is_some_and(f64::is_finite) {
                Ok(())
            } else {
                Err("Recipe numbers must be finite.".to_string())
            }
        }
        _ => Ok(()),
    }
}

fn companion_flag(state: &RemoteState, key: &str) -> bool {
    state
        .companion
        .as_ref()
        .and_then(|c| c.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn is_live_show(state: &RemoteState) -> bool {
    state.transport.is_some()
        || state
            .companion
            .as_ref()
            .and_then(|c| c.get("live").or_else(|| c.get("show_mode")))
            .and_then(Value::as_bool)
            .unwrap_or(false)
        || matches!(state.params.get("/show/live"), Some(ParamValue::Bool(true)))
}

fn text_result(value: &Value) -> Value {
    let text = serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": value,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with(allow_make: bool, allow_shaders: bool, live: bool) -> RemoteState {
        RemoteState {
            companion: Some(json!({
                "enabled": true,
                "allow_make_things": allow_make,
                "allow_write_shaders": allow_shaders,
                "live": live,
            })),
            ..RemoteState::default()
        }
    }

    fn snow_args() -> Value {
        json!({
            "kind": "room_effect",
            "name": "Soft Snow",
            "line": "Slow snowflakes drifting over the shelves",
            "recipe": { "preset": "snow", "speed": 0.6, "flash_hz": 0.5 }
        })
    }

    #[test]
    fn companion_only_profile_and_disabled_right_are_refused_in_words() {
        let state = state_with(true, false, false);
        let err = handle(&snow_args(), &state, McpProfile::Companion)
            .err()
            .unwrap_or_default();
        assert!(err.contains("Companion-only"), "{err}");

        let off = state_with(false, false, false);
        let err = handle(&snow_args(), &off, McpProfile::Show)
            .err()
            .unwrap_or_default();
        assert!(err.contains("May make looks and effects for me"), "{err}");
    }

    #[test]
    fn valid_recipe_returns_try_card_and_live_show_only_suggests() {
        let state = state_with(true, false, false);
        let (res, cmds) =
            handle(&snow_args(), &state, McpProfile::Show).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(res["structuredContent"]["status"], "try");
        assert_eq!(res["structuredContent"]["keep_prompt"], "Keep it?");
        assert_eq!(res["structuredContent"]["saved"], false);
        assert_eq!(cmds.len(), 1);
        assert!(matches!(
            &cmds[0],
            RemoteCommand::Companion(CompanionCommand::Card { body, .. })
                if body.contains("Keep it?")
        ));

        let live = state_with(true, false, true);
        let (live_res, live_cmds) =
            handle(&snow_args(), &live, McpProfile::Studio).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(live_res["structuredContent"]["status"], "suggested");
        assert!(live_cmds.is_empty());
    }

    #[test]
    fn invalid_raw_code_and_unsafe_recipes_are_refused_and_never_drawn() {
        let no_shader = state_with(true, false, false);
        let with_shader = json!({
            "kind": "look",
            "name": "Raw Shader",
            "shader": "fn main() {}",
            "recipe": { "preset": "custom" }
        });
        assert!(handle(&with_shader, &no_shader, McpProfile::Studio).is_err());

        let nested_code = json!({
            "kind": "look",
            "name": "Nested Code",
            "recipe": { "blocks": [{ "wgsl": "bad" }] }
        });
        assert!(handle(&nested_code, &no_shader, McpProfile::Studio).is_err());

        let fast_flash = json!({
            "kind": "look",
            "name": "Too Bright",
            "recipe": { "flash_hz": 8.0 }
        });
        let err = handle(&fast_flash, &no_shader, McpProfile::Studio)
            .err()
            .unwrap_or_default();
        assert!(err.contains("flash"), "{err}");

        let bad_kind = json!({
            "kind": "system_shell",
            "name": "Oops",
            "recipe": { "preset": "x" }
        });
        assert!(handle(&bad_kind, &no_shader, McpProfile::Studio).is_err());

        let shader_ok = state_with(true, true, false);
        assert!(handle(&with_shader, &shader_ok, McpProfile::Studio).is_ok());
    }
}
