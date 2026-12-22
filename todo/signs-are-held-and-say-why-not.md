---
id: signs-are-held-and-say-why-not
title: A sign is held 0.8 s, 1.5 s for weighty things, and a row says why it did not fire
status: open
priority: 2
area: ui
files: [crates/lumap-core/src/cammap.rs, crates/lumap-app/src/editor/live_camera.rs]
depends: [hands-off-switch-while-live]
added: 2026-12-22
---
Split from things-that-answer-people on 2026-12-22. Now a sign counts after 0.18 s (`SIGN_HOLD` in crates/lumap-core/src/cammap.rs) whatever it does. The hold times are decided: 1.5 s for weighty things (Blackout, GO, stop the show), 0.8 s for the rest; hands-off-switch-while-live holds the numbers and the rule for a live show. A swipe is over at once and is never held; a fader follows a sign as it does now.

Build it first, with a reviewer who did not write it: it decides when Blackout comes on. A time set by hand on one tie would be an optional `hold` field in `CamMapping`, which is the show file's format: leave it out unless somebody needs it.

What a person sees: a ring on the row that closes while the sign is held, and when it was let go too soon *Why not?*: 'Saw an open hand for 0.3 s; it needs 0.8.'

Done: tests through `camera_events` that 0.7 s does nothing and 0.9 s fires once, that Blackout needs 1.5 s and lets go at once, and that the row says how long was missing.

## Docs & ADRs to update

- `docs/interactive/zones-and-gestures.md`; `docs/ordinary-names.txt` for new button names; `CHANGELOG.md`.
- ADR: none expected.
