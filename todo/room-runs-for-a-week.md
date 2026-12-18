---
id: room-runs-for-a-week
title: A room that can run for a week: readers that restart, old facts that look old, pictures that drift
status: open
priority: 2
area: ambient
files: [crates/lumap-sources/src/widget/weather.rs, crates/lumap-sources/src/live_input/mod.rs, crates/lumap-sources/src/live_input/notices.rs, crates/lumap-sources/src/live_input/device_status.rs, crates/lumap-session/src/state/session.rs, crates/lumap-session/src/state/rules.rs, crates/lumap-session/src/state/ambient_room.rs, crates/lumap-sources/src/live_input/awake.rs, crates/lumap-core/src/ambient.rs]
depends: []
added: 2026-12-15
---

What is wrong: **The weather opens a console window, and throws away a good forecast. Seen in
code.**
- `widget/weather.rs:39` starts `curl` with `Command::new`, not with lumap's own `background`
  (`live_input/mod.rs:26`), whose comment says why that matters: a black terminal pops up,
  possibly over a projector. Two requests, every 30 min.
- One failed refresh replaces the last good forecast with "No weather: ...", though it was half an
  hour old (`poll`, where `s.last` is overwritten). The place is also looked up again every time,
  so its name is sent every half hour for no reason.
- Fix: `background`; keep the last good answer with its time; remember the coordinates.

What is wrong: **The notification reader can die in silence. Seen in code.**
- When the helper ends, its thread ends (`live_input/notices.rs:396-437`). The state stays
  *Listening* and it is never started again, so the panel says "listening" for days. The music
  reader beside it does restart (`now_playing.rs:544-588`).

What is wrong: **"Wi-Fi lost" can be a rule that never fires. Parsing seen in code; the Windows
part suspected.**
- `parse_netsh` looks for the English words "State" and "connected" (`device_status.rs:349`). On
  Windows in another language it reads nothing. Microsoft also
  [documents](https://learn.microsoft.com/windows/win32/nativewifi/wi-fi-access-location-changes)
  that asking for the current Wi-Fi connection is refused unless the user allows location. Unknown
  is treated as "no change", and the card does not say it cannot see the Wi-Fi.

What is wrong: **Smaller ones. Seen in code unless marked.**
- `wall_is_needed` counts a test overlay even while live; the renderer and `stage_state` ignore it
  then (`ambient.rs:169`). `enter_show_mode` does not clear overlays (`state/session.rs:86`), so a
  test card left on keeps ambient away all evening behind "Standing by".
- Two rule actions, lamp mode and rumble, skip the command bus (`rules.rs:428, 446`), though the
  docs say every action goes through the same checks. So they leave no record.
- What a rule causes cannot start another rule (`rules.rs:222`): a rule's GO never sets off "Cue
  GO". That is a good guard against loops, but no screen says it.
- `ambient-room.toml` is written in place (`ambient_room.rs:129`), so a power cut can leave half a
  file, and an unreadable file counts as none, without a word.
- A part of the day changes at once, with no fade, at any size.
- Battery is read by two threads with the same script (`device_status.rs:286, 487`), beside
  separate helpers for notifications, music, telemetry and staying awake, each its own hidden
  PowerShell.

The plan: A room that can run for a week.

**What:** Every reader is watched, old facts look old, and nothing sits still on the glass.
**Why the user would notice:** After five days it still works, and where something is missing it
says so.
**How:** One `Feed` wrapper for all readers: running, last heard, restart with growing waits,
reason. A dead one is restarted and, after three tries, named in one *Room health* line. Join the
PowerShell helpers into one that prints a line for each fact. A widget's value carries its age;
past three periods it is drawn faint with "as of 14:20", and the last good weather is kept. The
room file is written to the side and renamed, with the last good copy kept. Still pieces drift a
few pixels over twenty minutes, inside their sharp part. Add a test that runs seven days on a fake
clock in seconds, with sleep, lost internet, a dead helper and both clock changes.
**Files:** new `sources/live_input/feed.rs`; `notices.rs`; `now_playing.rs`; `device_status.rs`;
`telemetry.rs`; `awake.rs`; `widget/weather.rs`; `session/state/ambient_room.rs`;
`core/ambient.rs` (drift).
**Needs:** `room-clock-never-stops`.
**Risk and fallback:** One helper for everything is one thing to fail: if it will not stay up,
fall back to the separate ones.
**Done when:** The seven day test is in CI; killing the notification helper in a test brings it
back and the panel says so meanwhile. Visible: *Room health: all well*.
**Size:** medium. **Value:** 4. **Sure:** 4.

**Order to build:** the four small cuts first, each on its own: delete the line in
`room-clock-never-stops`; the gate and switch on the white check with presence paused (2 and 3);
`background` for the weather (13); the welcome recipe (6). Then 1, 5, 6, 4, 2, 8, 7, and the rest.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/after-a-restart.md` -- reopening last state safely after restart.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-runs-for-a-week.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
