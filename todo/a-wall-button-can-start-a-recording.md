---
id: a-wall-button-can-start-a-recording
title: A wall button from a show file can start a recording from a plain link
status: open
priority: 1
area: security
files: [crates/lumap-session/src/state/control_room_ext.rs, crates/lumap-session/src/state/phone_wall_actions.rs, crates/lumap-session/src/state/shortcuts.rs]
depends: []
added: 2026-12-22
---
Found by reading, nothing run. A wall button whose action is `RuleAction::Param` with `/record/start` runs through `execute_wall_rule_action` (`state/control_room_ext.rs`) as `Actor::Person`, so the check in `recording_refused` (`state/control.rs`) lets it start a recording. A plain Room or Full link can press it (`phone_wall_actions.rs`, the phone pointer, a one-tap shortcut's address), and so can a hand sign on the wall menu. lumap's own menus do not make such a button: it comes from a show file written by hand or by somebody else.

Done: such a button starts no recording unless a person at this computer or a phone that joined pressed it, or never; it says why where it was pressed; it may stop one; the show file is not rewritten. A test through the real request with a plain link.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-aa55ba41262822737): Written in the second reading of a-recording-starts-only-from-a-person, not built or run: execute_wall_rule_action refuses it for every press, a joined phone's and Test included. Left: build, tests, and the shortcut's address, which still answers that it ran.

Note (2026-12-22, every-recording-start-says-who-asked): The refusal is now the one in lumap_core::recording::may_start (Asker::WallButton), not built or run. Still left: a phone and a shortcut's address that press the button are answered as if it ran, so the reason is only on the computer's status line.

Note (2026-12-22, worktree-agent-a50d67e53d311bdd2): Second reading of every-recording-start-says-who-asked, nothing run. The phone page is told: its press carries an action id and the refusal comes back in the done event. A shortcut's address no longer counts as run in the editor (TargetFailed) and the reason stays on the status line. Still left: the HTTP answers. serve_public_shortcut (web/batch7_routes.rs) and /api/wall/item/action without an action id answer 200 before the editor has run anything, and the server's RemoteState does not say what a button does, so it cannot answer 403 with recording_needs_a_person. The phone pointer (phone_pointer.rs, Select) drops the reason too.
