---
id: lab-never-locks-itself-out
title: The lab never locks itself out, and obeys the same rules as every other way in
status: open
priority: 1
area: lab
files: [crates/lumap-app/src/editor/lab/plugin.rs, crates/lumap-app/src/editor/lab/act.rs, crates/lumap-session/src/state/music.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-app/src/editor/lab/game.rs, crates/lumap-control/src/lab/server.rs, crates/lumap-control/src/lab/alias.rs, docs/developers/lab.md]
depends: []
added: 2026-12-15
---
What is wrong: **The lab locks itself out.** Seen in code, not run.
`lab/guard.rs:person_busy_reason` holds every changing request for 10 s and then answers 409 "The
person at the editor is ..." when:
- a scan waits for advice ("adjusting a camera scan"). When the camera sees nothing of the
  projector, a scan the lab started stops there (`live.rs:376-393`) and its sheet is hidden. From
  then on the next scan, `scan_control` `accept`, `retry` or `cancel`, and the `Scan anyway` click
  that `.claude/skills/lumap-show/SKILL.md:270-272` tells an agent to use, are all refused. Only a
  person at the computer can free it. `scan_control` `start` (`editor_ops.rs`) does not mark the
  scan as the lab's, so it stops at any advice and cannot be told to go on at all.
- any field has the caret (`plugin.rs`, `wants_keyboard`). A caret left in a name box by the owner
  an hour ago counts as typing now, and so does the caret the lab's own `type` leaves behind.
- Settings, the Go live check or a prompt is open, including one the lab's own click opened.
  *Fix*: let `scan_control`, `/lab/scan` and the lab's own UI events through a paused scan; count
  a person as typing only within 10 s of real input (`person_at` is already kept); skip dialogs
  opened by the lab; always release a lab scan that ended in advice. Tests: a blind lab scan
  followed by `cancel`, and `type` followed by `param`.

What is wrong: **The lab and the bus disagree.** Seen in code. The lab's `go` calls `cue_go_next`
directly (`act.rs:263-267`), so it skips the GO guard and the countdown that every other GO obeys
(`music.rs:98-114`). What is allowed live is written twice: in the command list, and again by hand
for lab actions (`command_bus.rs:refused_lab_action_live`). The lab can start only Room Breaker
(`lab/game.rs`, `builtin` is yes or no). *Fix*: lab actions that have a command call `dispatch`
with `Actor::Lab`; `game` takes a name.

What is wrong: **Two long lab calls may time out while the wall carries on.** Suspected.
`preview_clip` (up to 15 s of film, after a camera that may need 15 s to wake) and
`locate_controller` get the ordinary 30 s answer time (`lab/server.rs:47, 60-92`). *Fix*: give
both the long one.

What is wrong: **Stale instructions for agents.** Seen. The skill says the state and camera lists
print the camera's name raw (`SKILL.md:81-82`); `lab/alias.rs` and `docs/developers/lab.md` say the names
never leave. Trust the code, fix the skill.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.
