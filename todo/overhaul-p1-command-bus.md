---
id: overhaul-p1-command-bus
title: Build unified CommandBus and schemars protocol replacing Actions/Intent/route drift
status: open
priority: 1
area: arch
files: [crates/lumap-app/src/editor/state/intent.rs, crates/lumap-app/src/editor/panels/mod.rs, crates/lumap-app/src/editor/panels/command_palette.rs, crates/lumap-control/src/lab/routes.rs, crates/lumap-control/src/lab/batch4_routes.rs, crates/lumap-control/src/web/mod.rs]
depends: [overhaul-p1-stage-arbiter]
added: 2026-12-12
---
Unify lumap's 9 fragmented command dispatch surfaces behind one typed `CommandBus` and single source of metadata.

What & Why:
- `panels::Actions` (87-91 fields), `Shortcuts` (26), `CommandOp` (30), dead `intent.rs` (0 callers, 11 invalid string intents, conflicting `Place` strings vs `presenter.rs`), `lab/routes.rs` (993 lines) + `batch4_routes.rs`, `web/mod.rs` (double JSON parsing in `route` + `commands`), `mcp.rs`, OSC/MIDI, and Assistant duplicate command logic and drift in wire formats (e.g., `/lightbar/mode` display labels vs slugs).

Changes:
1. Define canonical `Command` / `Query` enums and `Command::meta() -> CommandMeta { id, title, shortcut, says, place, live_policy, undo_mode, risk, auth_scope }` deriving `schemars::JsonSchema`.
2. Route Desktop UI, Shortcuts, Command Palette, Lab HTTP, Phone Remote, AI Assistant, MCP, OSC/MIDI, and Rules through `dispatch(CommandEnvelope { actor, command, dry_run, batch_id })` with centralized AuthScope, LivePolicy, BusyGuard, CameraPrivacy Audit Log, Actor-tagged Undo, and EventBus broadcast.
3. Delete dead `intent.rs` and duplicate `lab/policy.rs`; collapse `Actions` & `CommandOp`; fix `web/mod.rs` double-parsing (`parse_request` once); split `lab/routes.rs` (993 lines) and dissolve `batch4_routes.rs` into domain submodules; unify canonical parameter wire slugs.

Done looks like:
- `Command` JSON Schema generation & round-trip proptests, parity test covering Palette/Lab/Remote/MCP/OSC dispatch, and all route files comfortably under 600 lines.
