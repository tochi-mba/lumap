---
id: ambient-followers-lose-the-dead-wait
title: *Stay before switching* leaves the follower settings until it works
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

**Done looks like.** Remove now; it comes back with `pick-the-wall-you-are-looking-at`, which gives followers a wait before they move. The control, its hover and `feed_follower_position` go. A kittest opens *Follower fine tuning* and finds no *Stay before switching* in the accessibility tree, and the other settings there still by name. A file that still holds the old value opens with no error and no warning, and the value is ignored.

**UI/UX.** The control is gone and nothing else moves: the other rows keep their order and values. No guide page names it, so none changes; its line in `docs/ordinary-names.txt` goes. The phone and the wall do not change.

**Owner decision.** none of D1 to D14 binds it. The lead decided on 2026-12-22: a control that does nothing is a lie on screen, so it goes now.

## Docs & ADRs to update

- `docs/ordinary-names.txt`; the card room-mode-followers-zones-and-snapshots.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, lane-text): Second reading 2026-12-22 (crew 3's readers; read, not run): confirmed at this commit. `feed_follower_position` (state/ambient_follower.rs 609) is the only reader of the followers' `dwell_ms` (618), and only tests call it (state/ambient_follower_tests.rs and state/notify_tests.rs 294 and 301). When the function goes, those two tests in notify_tests.rs need another way to move the follower: the real one, not a stand-in.
