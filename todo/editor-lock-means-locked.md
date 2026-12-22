---
id: editor-lock-means-locked
title: Editor: a locked surface cannot be changed, and does not catch clicks
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/map_actions.rs, crates/lumap-session/src/state/objects.rs, crates/lumap-app/src/editor/handles/drag.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Lock holds only on the canvas: Fill the whole picture, Align, the Precise fields and Delete all change a locked surface (map_actions.rs 185, objects.rs 635), and a locked surface still catches clicks and blocks dragging what is under it (drag.rs 318-319). Done: every edit of a locked surface is refused in one place in the session with one status line, clicks pass through it, and a test tries each way in.

Added 2026-12-22 (to-do review).

Where it lives (seen by grep): the lock is `surface.locked`, set by `set_locked` and offered
as "Lock  (L)" / "Unlock  (L)" and "Lock" / "Unlock" in `crates/lumap-app/src/editor/panels/steps/map_actions.rs`;
"Fill the whole picture" is in the same file and in `surface_shape.rs` and
`map_inspector.rs`; the drag code that already honours it is `crates/lumap-app/src/editor/handles/drag.rs`; the
edits are in `crates/lumap-session/src/state/objects.rs` and `objects_layout.rs`; the Precise fields are
`crates/lumap-app/src/editor/panels/steps/surface_precise.rs`.

UI/UX:
- A locked surface shows a small padlock with the word "Locked" in the tree and on its card
  (not colour alone). Its edit controls are disabled, each with the reason on hover: "Locked.
  Press L to unlock."
- Any edit that still reaches it (a key, OSC, the phone, the lab) is refused in one place in
  the session with one status line: "Left wall is locked. Press L to unlock it."
- A click on a locked surface on the canvas goes to what is under it; it is still selected
  from the tree, so it can be unlocked. Delete on a locked surface is refused the same way.
- Lock and unlock stay one undo step each. Cues and live values (opacity, level) still play
  on a locked surface: lock is about its shape and place, say so in the guide.
UI/UX rules for the editor tasks: every new control has an accessible name, a hover line in plain words and a key where it fits; a refused action says why in the status line with the next step; every edit is one undo step whose label is words ("Move Left wall"), not an address; nothing here changes what is on the projector during a show beyond the edit itself. New keys go in the shortcut list the guide page is made from (`docs/reference/shortcuts.md` is generated) and in `docs/design/canvas.md`; a `CHANGELOG.md` line each. The guide page is `docs/design/align-lock-order.md`.

Done looks like, added: one test per way in (Fill the whole picture, each Align choice, a
Precise field, Delete, an arrow key, a drag, a parameter patch over OSC for a corner) finds
the surface unchanged and the one status line; a UI test in `crates/lumap-app/src/editor/ui_tests/handle_drag_tests.rs`
drags a surface lying under a locked one.

Size: one change.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a5cf9941b20a54db7): Written 2026-12-22, not built or run: see docs/plans/untested/editor-lock-means-locked.md

Note (2026-12-22, second reading): the lead's rule replaces "a parameter patch over OSC for a corner" and "the phone" above: a lock is against a hand in the editor. Cues, fades, rules, OSC, MIDI, the phone, Undo and opening a show are never refused. Left: `create_group` (`crates/lumap-session/src/state/groups.rs`) may take in a locked surface and change its layer; moving a group refuses it whole when one member is locked.

Note (2026-12-22, worktree-agent-a5cf9941b20a54db7): Last reading, for the lead's rule (a program outside a show is like a hand in the editor): outside a show the lab and the companion are refused a corner or a layer of a locked surface, but MCP and the assistant are not. `execute_command` in `crates/lumap-session/src/state/command_bus.rs` lists `Actor::Mcp` and `Actor::Assistant` in `by_controller`, so their `SetParam` goes to `handle_control` (no guard, no undo step) instead of `set_param`. They were not refused before this change either. Wanted: refused outside a show with the lock's line, never during one.

Note (2026-12-22, worktree-agent-a5cf9941b20a54db7): Lead: a group with a locked member refuses to move and names the locked member; this stays as it is.

Note (2026-12-22, worktree-agent-a5cf9941b20a54db7): Automatic repairs, follow and rescan still move a locked surface, and nothing says so: *Put the picture back* (`crates/lumap-session/src/follow/realign.rs`, `edit_repair`), the redesign after a thing moved (`apply_redesign` in `crates/lumap-session/src/follow.rs`), and taking a new scan (`crates/lumap-session/src/scan/adopt.rs`; `apply_edits` in `crates/lumap-session/src/scan/rematch_surfaces.rs`). To decide: leave them, or skip the locked ones and name them. *Align with the camera* (`crates/lumap-app/src/editor/scan/align/mod.rs`) and *Fit to scan* already skip them and say so.

Note (2026-12-22, worktree-agent-a5cf9941b20a54db7): A button on the wall that sets a value (`RuleAction::Param` in `execute_wall_rule_action`, `crates/lumap-session/src/state/control_room_ext.rs`) is sent as `Actor::Person`, so outside a show it takes `set_param` and is refused a corner or a layer of a locked surface; the same action run by a rule is not. During a show neither is refused. Wanted: the button is a rule's action, so it goes past the lock.
