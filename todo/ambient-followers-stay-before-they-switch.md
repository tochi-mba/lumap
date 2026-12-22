---
id: ambient-followers-stay-before-they-switch
title: *Stay before switching* makes a follower wait, or the setting goes
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient/followers.rs, crates/lumap-session/src/state/ambient_follower.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** *Stay before switching* in `steps/ambient/followers.rs` sets `dwell_ms`. The code that would use it is behind `feed_follower_position` in `state/ambient_follower.rs`, which nothing calls.

**What a person meets.** They set 2000 ms so that walking past does not pull the picture away, and it makes no difference.

**Done looks like.** Decide first: wire it or remove it, and say which in the change. Removed means the control, its hover, its sentence in the guide and its entry in `docs/terms.json` go, and an old file that still holds the value opens with no error and no warning. Never leave it greyed with no reason. Wired: the follower's real way of choosing a wall waits that long. A test sets the value by its label, moves a drawn person past a spot for less and for more than that time, and sees the picture stay and go.

**UI/UX.** Seconds read better than ms: "2.0 s". The label and hover stay as they are, since they say it well. The phone does not change. On the wall the change is the soft fade that is already there.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- No guide page names this setting today: add a line to `docs/ambient/pieces.md` or wherever followers are described if it is wired; the card room-mode-followers-zones-and-snapshots.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
