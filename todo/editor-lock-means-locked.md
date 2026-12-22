---
id: editor-lock-means-locked
title: Editor: a corner sent from outside leaves a locked surface alone
status: open
priority: 2
area: ui
files: [crates/lumap-session/src/state/locks.rs, crates/lumap-session/src/state/control.rs, crates/lumap-session/src/state/command_bus.rs]
depends: []
added: 2026-12-22
---
The editor's part is written and waits to be built and run: see
`docs/plans/untested/editor-lock-means-locked.md`. Every edit made in the editor or through the lab is
refused for a locked surface in `state/locks.rs`, clicks go through it, and its controls are greyed.

Left:
- A corner patch (`/surface/<id>/corner/<n>/<x|y>`) from OSC, MIDI, the phone, a rule, MCP or the
  assistant goes through `handle_control` in `state/control.rs` to `project.apply_patch` and still moves
  a locked surface. Refuse it with `locked_refusal`, answer the sender, and test it over OSC. It is a
  network door and can change a live wall, so it is built and run, not written blind. Opacity, level and
  cues must keep playing on a locked surface.
- Decide whether deleting a projector may take its locked surfaces along (it does now).
- When the first is done, take its sentence out of `docs/design/align-lock-order.md`.

Seen beside it: the shortcut list says Ctrl+A chooses the unlocked surfaces, but `select_all_on_output`
chooses locked ones too.

## Docs & ADRs to update

- `docs/design/align-lock-order.md`, `CHANGELOG.md`; rebuild `site/`. No ADR.

Note (2026-12-22, worktree-agent-afbb3a27303787d78): Written 2026-12-22, not built or run: see docs/plans/untested/editor-lock-means-locked.md
