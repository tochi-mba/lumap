//! The Co-Pilot's tools over the unified `CommandBus`: `lumap_command` (any [`Command`], dry-run
//! first so the approval card shows a structured diff and a canvas ghost), `lumap_query` (read
//! the show) and `preflight_check`. Every change it makes runs as [`Actor::Assistant`] (or, when it
//! answers the companion, as `Actor::Companion(asker)` under the companion's rights) and is kept
//! in an actor-tagged ledger so Undo takes back exactly the Co-Pilot's edits.

use super::assistant::{DiffLine, GhostKind, GhostShape};
use super::assistant_loop::{ToolCall, ToolExecutor, ToolPreview, ToolResult};
use super::Editor;
use crate::state::copilot_card::YesFrom;
use lumap_core::command::{
    command_schema_json, query_schema_json, schema_variant_tag, Actor, Command, CommandEnvelope,
    Query, Risk,
};
use lumap_core::companion::rights::{command_right_with, CompanionRight};
use lumap_core::geom::Vec2;
use lumap_core::params::{ParamAddress, ParamPatch};
use lumap_core::project::Project;
use lumap_core::warp::WarpKind;
use serde_json::{json, Value};
use std::sync::Arc;

/// Tool running one command on the bus.
pub const COMMAND_TOOL: &str = "lumap_command";
/// Tool answering one read-only query.
pub const QUERY_TOOL: &str = "lumap_query";
/// Tool giving the local scan pre-flight verdict.
pub const PREFLIGHT_TOOL: &str = "preflight_check";
/// Tool handing a companion conversation over to the full Co-Pilot for show work.
pub const HAND_OVER_TOOL: &str = "hand_over";
/// Most diff lines shown on one approval card.
pub const MAX_DIFF_LINES: usize = 40;

/// Command `cmd` tags permitted during a lightweight companion small-talk run.
pub const COMPANION_ALLOWED_COMMANDS: &[&str] = &[
    "companion_move",
    "companion_mood",
    "companion_look_at",
    "companion_quiet",
    "companion_card",
    "ambient_add_piece",
    "ambient_remove_piece",
    "ambient_replace_piece",
    "ambient_move_piece",
    "ambient_set_piece",
    "show_ambient",
    "toggle_ambient",
    "apply_atmosphere",
];

/// Query `query` tags permitted during a lightweight companion small-talk run.
pub const COMPANION_ALLOWED_QUERIES: &[&str] = &["ambient", "companion_zones", "companion_events"];

/// One change the Co-Pilot made: the whole show before and after it.
#[derive(Debug, Clone)]
pub struct AssistantEdit {
    /// What it did (the command's plain-English summary).
    pub label: String,
    /// The show just before.
    pub before: Arc<Project>,
    /// The show just after.
    pub after: Arc<Project>,
}

/// `cmd` tags and their fields, one line each, read from the command schema.
#[must_use]
pub fn schema_catalog(schema: &Value, tag: &str) -> Vec<(String, Vec<String>, String)> {
    let mut out = Vec::new();
    for variant in schema["oneOf"].as_array().into_iter().flatten() {
        let props = &variant["properties"];
        let Some(name) = schema_variant_tag(variant, tag) else {
            continue;
        };
        let fields = props
            .as_object()
            .map(|o| o.keys().filter(|k| *k != tag).cloned().collect())
            .unwrap_or_default();
        let doc = variant["description"].as_str().unwrap_or("").to_string();
        out.push((name.to_string(), fields, doc));
    }
    out
}

fn catalog_text_filtered(schema: &Value, tag: &str, allowed: Option<&[&str]>) -> String {
    schema_catalog(schema, tag)
        .into_iter()
        .filter(|(name, _, _)| allowed.is_none_or(|list| list.contains(&name.as_str())))
        .map(|(name, fields, doc)| {
            if fields.is_empty() {
                format!("- {name}: {doc}")
            } else {
                format!("- {name} {{{}}}: {doc}", fields.join(", "))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn catalog_text(schema: &Value, tag: &str) -> String {
    catalog_text_filtered(schema, tag, None)
}

/// Tool definitions (Messages API `tools` entries) for the lightweight companion small-talk run:
/// ambient & companion commands/queries plus [`HAND_OVER_TOOL`], never show-maker tools.
#[must_use]
pub fn companion_tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": COMMAND_TOOL,
            "description": format!(
                "Run one companion or ambient command. Pass {{\"command\": {{\"cmd\": <name>, ...fields}}}}. \
                 Commands:\n{}",
                catalog_text_filtered(&command_schema_json(), "cmd", Some(COMPANION_ALLOWED_COMMANDS))
            ),
            "input_schema": {
                "type": "object",
                "properties": {"command": {"type": "object", "description": "A companion or ambient command tagged by `cmd`."}},
                "required": ["command"]
            }
        }),
        json!({
            "name": QUERY_TOOL,
            "description": format!(
                "Read the ambient room, companion zones, or companion events. Pass {{\"query\": {{\"query\": <name>, ...fields}}}}. \
                 Queries:\n{}",
                catalog_text_filtered(&query_schema_json(), "query", Some(COMPANION_ALLOWED_QUERIES))
            ),
            "input_schema": {
                "type": "object",
                "properties": {"query": {"type": "object", "description": "A companion/ambient query tagged by `query`."}},
                "required": ["query"]
            }
        }),
        json!({
            "name": HAND_OVER_TOOL,
            "description": "Hand over to the full Co-Pilot for show work (surfaces, warps, cues, scans, cameras, or show settings) after telling the person and asking.",
            "input_schema": {
                "type": "object",
                "properties": {"reason": {"type": "string", "description": "Short summary of the show task requested."}},
                "required": ["reason"],
                "additionalProperties": false
            }
        }),
    ]
}

/// Tool definitions (Messages API `tools` entries) for the Co-Pilot.
#[must_use]
pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": COMMAND_TOOL,
            "description": format!(
                "Run one lumap command (dry-run checked, shown to the person, who approves it). \
                 Pass {{\"command\": {{\"cmd\": <name>, ...fields}}}}. Parameter addresses look like \
                 /show/master or /surface/<id>/opacity. Commands:\n{}",
                catalog_text(&command_schema_json(), "cmd")
            ),
            "input_schema": {
                "type": "object",
                "properties": {"command": {"type": "object", "description": "A command object tagged by `cmd`."}},
                "required": ["command"]
            }
        }),
        json!({
            "name": QUERY_TOOL,
            "description": format!(
                "Read the show. Pass {{\"query\": {{\"query\": <name>, ...fields}}}}. Queries:\n{}",
                catalog_text(&query_schema_json(), "query")
            ),
            "input_schema": {
                "type": "object",
                "properties": {"query": {"type": "object", "description": "A query object tagged by `query`."}},
                "required": ["query"]
            }
        }),
        json!({
            "name": PREFLIGHT_TOOL,
            "description": "Local scan quality verdict (contrast, coverage, trouble zones) for a projector, before asking for a photo.",
            "input_schema": {
                "type": "object",
                "properties": {"projector": {"type": "string", "description": "Projector id; empty for the first."}}
            }
        }),
    ]
}

/// The [`Command`] in a `lumap_command` call.
pub fn parse_command(call: &ToolCall) -> Result<Command, String> {
    let raw = if call.input.get("cmd").is_some() {
        call.input.clone()
    } else {
        call.input["command"].clone()
    };
    serde_json::from_value(raw).map_err(|e| format!("not a lumap command: {e}"))
}

/// The [`Query`] in a `lumap_query` call.
pub fn parse_query(call: &ToolCall) -> Result<Query, String> {
    let raw = if call.input.get("query").is_some_and(Value::is_object) {
        call.input["query"].clone()
    } else {
        call.input.clone()
    };
    serde_json::from_value(raw).map_err(|e| format!("not a lumap query: {e}"))
}

/// True when the call would change the show (a command that is not read-only).
#[must_use]
pub fn call_is_mutating(call: &ToolCall) -> bool {
    call.name == COMMAND_TOOL
        && parse_command(call).map_or(true, |c| c.meta().risk != Risk::ReadOnly)
}

/// The show after `cmd`, for commands whose effect is the project alone (`None` otherwise).
#[must_use]
pub fn simulate(project: &Project, cmd: &Command) -> Option<Project> {
    let mut p = project.clone();
    match cmd {
        Command::SetParam { address, value } => {
            let address = ParamAddress::parse(address).ok()?;
            p.apply_patch(&ParamPatch {
                address,
                value: value.clone(),
            })
            .ok()?;
        }
        Command::ApplyLook { look, surface } => {
            let found = lumap_core::looks::find(look)?;
            let targets: Vec<String> = match surface {
                Some(s) => vec![s.clone()],
                None => p.surfaces.iter().map(|s| s.id.clone()).collect(),
            };
            for s in &targets {
                found.apply(&mut p, s);
            }
        }
        Command::RenameSurface { old, new } => p.surface_mut(old)?.id.clone_from(new),
        Command::SetSurfaceNicknames { surface, nicknames } => {
            p.surface_mut(surface)?.nicknames.clone_from(nicknames);
        }
        Command::SetOverlay { output, overlay } => p.output_mut(output)?.overlay = *overlay,
        Command::ToggleBlackout => p.blackout = !p.blackout,
        Command::StoreCue { name, fade_seconds } => {
            let id = p.fresh_id(name);
            let values = lumap_core::cues::capture(&p);
            p.cues.push(lumap_core::cues::Cue {
                role: None,
                wait_for_go: false,
                id,
                name: name.clone(),
                fade_seconds: *fade_seconds,
                follow_seconds: None,
                values,
            });
        }
        _ => return None,
    }
    Some(p)
}

fn short(v: Option<&Value>) -> String {
    let Some(v) = v else {
        return "(none)".into();
    };
    let s = match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    if s.chars().count() > 60 {
        format!("{}...", s.chars().take(57).collect::<String>())
    } else {
        s
    }
}

fn keyed(items: &[Value]) -> bool {
    !items.is_empty() && items.iter().all(|v| v["id"].is_string())
}

fn diff_value(path: &str, a: Option<&Value>, b: Option<&Value>, out: &mut Vec<DiffLine>) {
    if a == b || out.len() > MAX_DIFF_LINES {
        return;
    }
    match (a, b) {
        (Some(Value::Object(x)), Some(Value::Object(y))) => {
            let keys: std::collections::BTreeSet<&String> = x.keys().chain(y.keys()).collect();
            for k in keys {
                let sub = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                diff_value(&sub, x.get(k), y.get(k), out);
            }
        }
        (Some(Value::Array(x)), Some(Value::Array(y)))
            if keyed(&[x.as_slice(), y.as_slice()].concat()) =>
        {
            let mut ids: Vec<&str> = x.iter().filter_map(|v| v["id"].as_str()).collect();
            for v in y {
                if let Some(id) = v["id"].as_str() {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
            for id in ids {
                let find = |arr: &Vec<Value>| arr.iter().find(|v| v["id"] == id).cloned();
                let (xa, ya) = (find(x), find(y));
                diff_value(&format!("{path}[{id}]"), xa.as_ref(), ya.as_ref(), out);
            }
        }
        _ => out.push(DiffLine {
            path: path.to_string(),
            before: short(a),
            after: short(b),
        }),
    }
}

/// Structured before/after lines between two shows (at most [`MAX_DIFF_LINES`]).
#[must_use]
pub fn diff_projects(before: &Project, after: &Project) -> Vec<DiffLine> {
    let (Ok(a), Ok(b)) = (serde_json::to_value(before), serde_json::to_value(after)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    diff_value("", Some(&a), Some(&b), &mut out);
    if out.len() > MAX_DIFF_LINES {
        out.truncate(MAX_DIFF_LINES);
        out.push(DiffLine {
            path: "...".into(),
            before: String::new(),
            after: "more changes".into(),
        });
    }
    out
}

/// A warp's outline in normalised output space (eight points per edge).
#[must_use]
pub fn outline(warp: &WarpKind) -> Vec<[f32; 2]> {
    const N: u32 = 8;
    let mut pts = Vec::with_capacity((N * 4) as usize);
    let edges: [(Vec2, Vec2); 4] = [
        (Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0)),
        (Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0)),
        (Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)),
        (Vec2::new(0.0, 1.0), Vec2::new(0.0, 0.0)),
    ];
    for (a, b) in edges {
        for i in 0..N {
            let t = f64::from(i) / f64::from(N);
            let p = warp.uv_to_output(a + (b - a) * t);
            pts.push([p.x as f32, p.y as f32]);
        }
    }
    pts
}

/// Surfaces the change touches, as outlines after it (removed ones as they were).
#[must_use]
pub fn ghost_shapes(before: &Project, after: &Project) -> Vec<GhostShape> {
    let mut out = Vec::new();
    for s in &after.surfaces {
        let kind = match before.surface(&s.id) {
            None => GhostKind::Added,
            Some(old) if old != s => GhostKind::Changed,
            Some(_) => continue,
        };
        out.push(GhostShape {
            output: s.output.clone(),
            surface: s.id.clone(),
            points: outline(&s.warp),
            kind,
        });
    }
    for s in &before.surfaces {
        if after.surface(&s.id).is_none() {
            out.push(GhostShape {
                output: s.output.clone(),
                surface: s.id.clone(),
                points: outline(&s.warp),
                kind: GhostKind::Removed,
            });
        }
    }
    out
}

/// What `cmd` would change: the structured diff and the ghost of each surface it touches, from
/// [`simulate`]; a command whose effect is not the project alone is one `stage` line saying what
/// it does (and a new surface's default outline).
fn simulated_change(
    project: &Project,
    cmd: &Command,
    says: &str,
) -> (Vec<DiffLine>, Vec<GhostShape>) {
    match simulate(project, cmd) {
        Some(after) => (
            diff_projects(project, &after),
            ghost_shapes(project, &after),
        ),
        None => (
            vec![DiffLine {
                path: "stage".into(),
                before: String::new(),
                after: says.to_string(),
            }],
            match cmd {
                Command::AddSurface { output } => vec![GhostShape {
                    output: output.clone(),
                    surface: "new surface".into(),
                    points: outline(&WarpKind::default()),
                    kind: GhostKind::Added,
                }],
                _ => Vec::new(),
            },
        ),
    }
}

/// The answer to an MCP `lumap_preview`: `cmd` tried on the bus as `actor` without running it
/// (the dry-run verdict, which leaves the show, its undo history and its unsaved flag alone),
/// with the structured diff and the ghost outlines it would make.
pub fn dry_run_answer(editor: &mut Editor, actor: Actor, cmd: &Command, now: f64) -> Value {
    let meta = cmd.meta();
    let verdict = editor.dispatch(
        CommandEnvelope {
            actor,
            command: cmd.clone(),
            dry_run: true,
            batch_id: None,
        },
        now,
    );
    let ambient = cmd
        .ambient_request()
        .and_then(|r| editor.ambient_resolve(&r, false).ok());
    let (diff, ghost) = match ambient {
        Some(op) => (
            vec![DiffLine {
                path: "ambient".into(),
                before: String::new(),
                after: op.says(),
            }],
            Vec::new(),
        ),
        None => simulated_change(&editor.project, cmd, &meta.says),
    };
    json!({
        "ok": verdict.is_ok(),
        "refused": verdict.err(),
        "command": meta.id,
        "says": meta.says,
        "diff": diff,
        "ghost": ghost,
    })
}

/// Answers a read-only [`Query`] from the editor, with optional companion-mode filtering.
#[must_use]
pub fn answer_query_for(editor: &Editor, query: &Query, for_companion: bool) -> Value {
    let p = &editor.project;
    let mut val = match query {
        Query::State => json!({
            "name": p.name,
            "show_mode": editor.show_mode,
            "blackout": p.blackout,
            "master": p.master,
            "outputs": p.outputs.iter().map(|o| json!({"id": o.id, "width": o.width, "height": o.height, "enabled": o.enabled})).collect::<Vec<_>>(),
            "surfaces": p.surfaces.len(),
            "sources": p.sources.len(),
            "cues": p.cues.len(),
            "unsaved": editor.dirty,
        }),
        Query::StageState => json!({ "stage": format!("{:?}", editor.stage_state()) }),
        Query::Ambient => editor.ambient_listing_json(for_companion),
        Query::Surfaces => Value::Array(
            p.surfaces
                .iter()
                .map(|s| {
                    json!({
                        "id": s.id, "output": s.output, "source": s.source,
                        "visible": s.visible, "opacity": s.opacity, "outline": outline(&s.warp),
                    })
                })
                .collect(),
        ),
        Query::Cues => json!({
            "cues": p.cues.iter().map(|c| json!({"id": c.id, "name": c.name, "fade_seconds": c.fade_seconds, "follow_seconds": c.follow_seconds, "waits_for_go": c.wait_for_go || c.follow_seconds.is_none()})).collect::<Vec<_>>(),
        }),
        Query::CompanionZones => super::state::companion_view::companion_zones_json(editor),
        Query::CompanionEvents { since } => editor.companion_events_json(since.unwrap_or(0)),
        Query::Logs { .. } => json!({ "status": editor.status }),
        Query::Activity { limit } => {
            let audit = editor.bus.recent_audit();
            let n = limit.unwrap_or(20).min(audit.len());
            json!({ "activity": audit.iter().skip(audit.len() - n).collect::<Vec<_>>() })
        }
        Query::CommandSchema => json!({
            "command": command_schema_json(),
            "query": query_schema_json(),
        }),
    };
    scrub_value_paths(editor, &mut val);
    val
}

/// Answers a read-only [`Query`] from the editor.
#[must_use]
pub fn answer_query(editor: &Editor, query: &Query) -> Value {
    answer_query_for(editor, query, false)
}

/// Replaces any known local filesystem paths in `text` (JSON-escaped `\\`, raw, and forward-slash
/// forms) so tool results never leak them.
#[must_use]
pub fn scrub_local_paths(editor: &Editor, text: &str) -> String {
    let replace_variants = |mut s: String, raw: &str, token: &str| -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return s;
        }
        // Replace JSON-escaped `\\` first so no stray backslash remains after scrubbing.
        s = s.replace(&trimmed.replace('\\', "\\\\"), token);
        s = s.replace(trimmed, token);
        s = s.replace(&trimmed.replace('\\', "/"), token);
        s
    };
    let mut out = replace_variants(
        text.to_string(),
        &editor.project.companion.avatar_path,
        "[face]",
    );
    if let Some(rig) = &editor.project.companion.avatar_rig {
        match rig {
            lumap_core::companion::AvatarRig::SpriteSheet(s) => {
                out = replace_variants(out, &s.path, "[face-rig]");
            }
            lumap_core::companion::AvatarRig::Layered(l) => {
                for p in [
                    l.base_path.as_str(),
                    l.eyes_open_path.as_str(),
                    l.eyes_closed_path.as_str(),
                    l.mouth_closed_path.as_str(),
                    l.mouth_open_path.as_str(),
                ] {
                    out = replace_variants(out, p, "[face-rig]");
                }
            }
        }
    }
    for source in &editor.project.sources {
        match &source.kind {
            lumap_core::project::SourceKind::Image { path }
            | lumap_core::project::SourceKind::Video { path, .. }
            | lumap_core::project::SourceKind::Sequence { path, .. } => {
                out = replace_variants(out, path, "[media]");
            }
            _ => {}
        }
    }
    for track in &editor.project.soundtrack.tracks {
        out = replace_variants(out, &track.path, "[sound]");
    }
    if let Some(p) = &editor.path {
        out = replace_variants(out, p.to_string_lossy().as_ref(), "[show]");
        if let Some(parent) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
            out = replace_variants(out, parent.to_string_lossy().as_ref(), "[show-dir]");
        }
    }
    if let Some(home) = dirs::home_dir() {
        out = replace_variants(out, home.to_string_lossy().as_ref(), "[home]");
    }
    out
}

fn scrub_value_paths(editor: &Editor, val: &mut Value) {
    match val {
        Value::String(s) => *s = scrub_local_paths(editor, s),
        Value::Array(arr) => {
            for item in arr {
                scrub_value_paths(editor, item);
            }
        }
        Value::Object(map) => {
            for item in map.values_mut() {
                scrub_value_paths(editor, item);
            }
        }
        _ => {}
    }
}

fn is_companion_command(cmd: &Command) -> bool {
    let Ok(v) = serde_json::to_value(cmd) else {
        return false;
    };
    v["cmd"]
        .as_str()
        .is_some_and(|tag| COMPANION_ALLOWED_COMMANDS.contains(&tag))
}

fn is_companion_query(q: &Query) -> bool {
    let Ok(v) = serde_json::to_value(q) else {
        return false;
    };
    v["query"]
        .as_str()
        .is_some_and(|tag| COMPANION_ALLOWED_QUERIES.contains(&tag))
}

/// The Co-Pilot's tools over one editor (the app's, or a CLI-loaded one).
pub struct BusTools<'a> {
    /// The editor the commands run on.
    pub editor: &'a mut Editor,
    /// Where each applied change is recorded for actor-tagged undo.
    pub ledger: &'a mut Vec<AssistantEdit>,
    /// Read-only steps run without asking.
    pub auto_approve_read_only: bool,
    /// Show clock for dispatch.
    pub now: f64,
}

impl BusTools<'_> {
    fn preview_command(&mut self, call: &ToolCall, actor: Actor, who: Option<&str>) -> ToolPreview {
        let cmd = match parse_command(call) {
            Ok(c) => c,
            Err(e) => {
                return ToolPreview {
                    refused: Some(e),
                    ..ToolPreview::default()
                }
            }
        };
        let meta = cmd.meta();
        let env = CommandEnvelope {
            actor,
            command: cmd.clone(),
            dry_run: true,
            batch_id: who.map(str::to_string),
        };
        if let Err(why) = self.editor.dispatch(env, self.now) {
            return ToolPreview {
                refused: Some(format!("{} was refused: {why}", meta.id)),
                ..ToolPreview::default()
            };
        }
        // An ambient change says what its names came to: "put the globe on wall-right".
        if let Some(op) = cmd
            .ambient_request()
            .and_then(|r| self.editor.ambient_resolve(&r, false).ok())
        {
            return ToolPreview {
                needs_approval: true,
                summary: format!("{} ({})", meta.title, op.says()),
                diff: vec![DiffLine {
                    path: "ambient".into(),
                    before: String::new(),
                    after: op.says(),
                }],
                ..ToolPreview::default()
            };
        }
        let (diff, ghost) = simulated_change(&self.editor.project, &cmd, &meta.says);
        // What the companion must ask first always gets a card, read-only or not.
        let companion_asks = matches!(actor, Actor::Companion(_))
            && command_right_with(&cmd, &self.editor.companion_right_context(&cmd))
                != CompanionRight::DoesIt;
        ToolPreview {
            needs_approval: companion_asks
                || !(self.auto_approve_read_only && meta.risk == Risk::ReadOnly),
            uses_photo: meta.camera_sensitive,
            summary: format!("{} ({})", meta.title, meta.says),
            diff,
            ghost,
            refused: None,
        }
    }

    fn run_command(
        &mut self,
        call: &ToolCall,
        actor: Actor,
        who: Option<&str>,
        approved: Option<YesFrom>,
    ) -> (String, bool) {
        let cmd = match parse_command(call) {
            Ok(c) => c,
            Err(e) => return (e, true),
        };
        let says = cmd.meta().says;
        let before = Arc::new(self.editor.project.clone());
        let undo_len = self.editor.history.undo_len();
        let mut env = CommandEnvelope::new(actor, cmd);
        let out = if matches!(actor, Actor::Companion(_)) {
            // The owner's yes rides along only when they approved this step's card; a step that
            // showed no card meets the gate as it is (asks-first is then held, not run).
            env.batch_id = who.map(str::to_string);
            if let Some(from) = approved {
                self.editor.dispatch_approved(env, self.now, from)
            } else {
                self.editor.dispatch(env, self.now)
            }
        } else {
            self.editor.dispatch(env, self.now)
        };
        if self.editor.project != *before {
            if self.editor.history.undo_len() > undo_len {
                self.editor.history.name_top(format!("Co-Pilot: {says}"));
            }
            self.ledger.push(AssistantEdit {
                label: says,
                before,
                after: Arc::new(self.editor.project.clone()),
            });
        }
        match out {
            Ok(o) => (serde_json::to_string(&o).unwrap_or_default(), false),
            Err(e) => (e, true),
        }
    }
}

impl BusTools<'_> {
    /// Previews `call`, refusing show-maker tools when `companion_only` is true.
    pub fn preview_for(&mut self, call: &ToolCall, companion_only: bool) -> ToolPreview {
        self.preview_as(call, companion_only, Actor::Assistant, None)
    }

    /// The plain refusal when `actor` is the companion and the rights table says it never runs
    /// `call` (checked before anything else, so it is refused outright, not offered as a card).
    fn companion_never(&self, call: &ToolCall, actor: Actor) -> Option<String> {
        if !matches!(actor, Actor::Companion(_)) || call.name != COMMAND_TOOL {
            return None;
        }
        self.editor
            .companion_never_sentence(&parse_command(call).ok()?)
    }

    /// [`Self::preview_for`] as `actor`: as `Actor::Companion(asker)` the companion's rights
    /// apply (never is refused with a plain sentence, asks-first always gets a card, a guest's
    /// 20 seconds are checked, `who` being the phone that asked).
    pub fn preview_as(
        &mut self,
        call: &ToolCall,
        companion_only: bool,
        actor: Actor,
        who: Option<&str>,
    ) -> ToolPreview {
        if let Some(why) = self.companion_never(call, actor) {
            return ToolPreview {
                refused: Some(why),
                ..ToolPreview::default()
            };
        }
        match call.name.as_str() {
            COMMAND_TOOL => {
                if companion_only
                    && parse_command(call)
                        .as_ref()
                        .is_ok_and(|c| !is_companion_command(c))
                {
                    return ToolPreview {
                        refused: Some(
                            "That command needs the full Co-Pilot; ask the person and call hand_over(reason)."
                                .into(),
                        ),
                        ..ToolPreview::default()
                    };
                }
                self.preview_command(call, actor, who)
            }
            QUERY_TOOL => match parse_query(call) {
                Ok(q) if companion_only && !is_companion_query(&q) => ToolPreview {
                    refused: Some(
                        "That query needs the full Co-Pilot; ask the person and call hand_over(reason)."
                            .into(),
                    ),
                    ..ToolPreview::default()
                },
                Ok(q) => {
                    let photo = wants_room_photo(call);
                    ToolPreview {
                        needs_approval: photo || !self.auto_approve_read_only,
                        uses_photo: photo,
                        summary: format!("Read {q:?}"),
                        ..ToolPreview::default()
                    }
                }
                Err(e) => ToolPreview {
                    refused: Some(e),
                    ..ToolPreview::default()
                },
            },
            PREFLIGHT_TOOL if !companion_only => ToolPreview {
                needs_approval: !self.auto_approve_read_only,
                summary: "Check the scan locally".into(),
                ..ToolPreview::default()
            },
            HAND_OVER_TOOL => {
                let reason = call.input["reason"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Show work requested");
                ToolPreview {
                    needs_approval: true,
                    summary: format!("Hand over to full Co-Pilot: {reason}"),
                    ..ToolPreview::default()
                }
            }
            other => ToolPreview {
                refused: Some(format!("unknown tool {other:?}")),
                ..ToolPreview::default()
            },
        }
    }

    /// Executes `call`, enforcing `companion_only` restrictions and scrubbing local paths when true.
    pub fn execute_for(&mut self, call: &ToolCall, companion_only: bool) -> ToolResult {
        self.execute_as(call, companion_only, Actor::Assistant, None)
    }

    /// [`Self::execute_for`] as `actor`; as `Actor::Companion(asker)` the command goes through the
    /// bus as the companion (its rights, a guest's 20 seconds for the phone `who`, *Undo what it
    /// did tonight*).
    pub fn execute_as(
        &mut self,
        call: &ToolCall,
        companion_only: bool,
        actor: Actor,
        who: Option<&str>,
    ) -> ToolResult {
        self.execute_approved_as(call, companion_only, actor, who, None)
    }

    /// [`Self::execute_as`], where `approved` says where the owner said yes to this step's
    /// approval card, if they did (only then does an asks-first companion step run, and only a
    /// yes at the computer opens one of lumap's own controls).
    pub fn execute_approved_as(
        &mut self,
        call: &ToolCall,
        companion_only: bool,
        actor: Actor,
        who: Option<&str>,
        approved: Option<YesFrom>,
    ) -> ToolResult {
        self.execute_with_photo(call, companion_only, actor, who, approved, false, None)
    }

    /// [`Self::execute_approved_as`], attaching `pending_png` strictly when the tool asks for a
    /// room photo **and** both `allow_photos` and `companion.allow_camera_view` are enabled.
    #[allow(clippy::too_many_arguments)]
    pub fn execute_with_photo(
        &mut self,
        call: &ToolCall,
        companion_only: bool,
        actor: Actor,
        who: Option<&str>,
        approved: Option<YesFrom>,
        allow_photos: bool,
        pending_png: Option<(&[u8], u32, u32)>,
    ) -> ToolResult {
        let never = self.companion_never(call, actor);
        let (mut content, is_error) = match call.name.as_str() {
            COMMAND_TOOL if never.is_some() => (never.unwrap_or_default(), true),
            COMMAND_TOOL => match parse_command(call) {
                Ok(ref c) if companion_only && !is_companion_command(c) => (
                    "That command needs the full Co-Pilot; call hand_over(reason).".into(),
                    true,
                ),
                _ => self.run_command(call, actor, who, approved),
            },
            QUERY_TOOL => match parse_query(call) {
                Ok(ref q) if companion_only && !is_companion_query(q) => (
                    "That query needs the full Co-Pilot; call hand_over(reason).".into(),
                    true,
                ),
                Ok(q) => (
                    answer_query_for(self.editor, &q, companion_only).to_string(),
                    false,
                ),
                Err(e) => (e, true),
            },
            PREFLIGHT_TOOL if !companion_only => {
                let projector = call.input["projector"].as_str().unwrap_or("");
                let v = super::assistant_tools::preflight_check(self.editor, projector);
                let body = json!({
                    "projector": v.projector, "ok": v.ok, "brightness": v.brightness,
                    "contrast": v.contrast, "issues": v.issues, "summary": v.summary,
                });
                (body.to_string(), false)
            }
            HAND_OVER_TOOL => {
                let reason = call.input["reason"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Show work requested");
                (format!("Handed over to full Co-Pilot: {reason}"), false)
            }
            other => (format!("unknown tool {other:?}"), true),
        };
        let (attachment, photo_note) =
            attach_room_photo(self.editor, call, allow_photos, pending_png);
        if let Some(note) = photo_note {
            content = format!("{content}\n{note}");
        }
        content = scrub_local_paths(self.editor, &content);
        ToolResult {
            tool_use_id: call.id.clone(),
            content,
            is_error,
            attachment,
        }
    }
}

impl ToolExecutor for BusTools<'_> {
    fn tools(&self) -> Vec<Value> {
        tool_definitions()
    }

    fn preview(&mut self, call: &ToolCall) -> ToolPreview {
        self.preview_for(call, false)
    }

    fn is_mutating(&self, call: &ToolCall) -> bool {
        call_is_mutating(call)
    }

    fn execute(&mut self, call: &ToolCall) -> ToolResult {
        self.execute_for(call, false)
    }
}

#[path = "assistant_photo.rs"]
mod photo;
pub use photo::{attach_room_photo, wants_room_photo, ROOM_PHOTO_REFUSED};

#[cfg(test)]
#[path = "assistant_bus_tests.rs"]
mod tests;
