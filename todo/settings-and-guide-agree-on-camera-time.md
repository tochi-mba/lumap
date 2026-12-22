---
id: settings-and-guide-agree-on-camera-time
title: The setting and the guide give the same time for setting the camera
status: open
priority: 3
area: docs
files: [crates/lumap-app/src/editor/panels/settings.rs, docs/rig/scan.md, crates/lumap-session/src/scan/camera_set.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** The hover in `panels/settings.rs` says setting the camera "takes about 15 seconds". `docs/rig/scan.md` says "about 20 seconds with each projector". The code gives up after 30 s (`LIMIT` in `scan/camera_set.rs`).

**What a person meets.** Two numbers for one wait, and they cannot tell whether it hangs.

**Done looks like.** Take the time from real scans in the logs or on the rig, not from a guess, and say the same in both places, "with each projector" included. If no measurement is at hand, both say "up to half a minute with each projector", which the limit makes true.

**UI/UX.** Only the words change. The sheet goes on saying *Setting the camera: focus* while it waits. Phone and wall: no change.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/rig/scan.md`, then `cargo xtask docs`.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, worktree-agent-a970d3764e0d97856): Written 2026-12-22, not built or run: see docs/plans/untested/settings-and-guide-agree-on-camera-time.md
