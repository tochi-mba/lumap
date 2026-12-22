---
id: a-recording-starts-only-from-a-person
title: A recording starts only from a person: close MCP, rules, hand signs and the Show link
status: open
priority: 1
area: security
files: [crates/lumap-session/src/state/control.rs, crates/lumap-session/src/state/rules.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/panels/steps/watch.rs, crates/lumap-control/src/web/roles.rs]
depends: []
added: 2026-12-22
---
Decision D2 (todo/owner-decisions-2026-12-22.md): a recording through the camera starts only from a
person. Written, not built or run: OSC, a rule, an MCP key and a link's bare token are refused, a phone
that joined keeps its button, and a stop works from every door. How, and what to check:
`docs/plans/untested/a-recording-starts-only-from-a-person.md`.

Left as decided (lead, 2026-12-22): Camera learn (it needs somebody in the room), the lab's
`recording` action (the lab runs only when the person started lumap with it; the **REC** badge
shows), the Co-Pilot's step after its approval card, `R`, *Record now*, a MIDI button, and *Record by
itself*, which is a person's standing choice.

What is left:

- Build it, run the tests in the plan, and have somebody who did not write it read it.
- `cargo xtask docs`: four guide pages changed.
- Two doors with to-dos of their own: `a-wall-button-can-start-a-recording` and
  `remote-keyboard-cannot-press-yes-in-lumap` (the phone keyboard and trackpad can also press *Record now*
  while the owner has them on).

## Docs & ADRs to update

- None beyond the pages the change already edits.

Note (2026-12-22, worktree-agent-aa55ba41262822737): Written 2026-12-22, not built or run: see docs/plans/untested/a-recording-starts-only-from-a-person.md
