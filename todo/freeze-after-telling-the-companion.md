---
id: freeze-after-telling-the-companion
title: lumap froze about a minute after a message to the companion; the cause is not proven
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/frame.rs, crates/lumap-session/src/watchdog.rs, crates/lumap-sources/src/live_input/gamepad/mod.rs]
depends: []
added: 2026-12-15
---
Rig, 2026-12-15, lumap 0.14.0. Last log line 03:21:24 'Told the companion. The Co-Pilot will answer'; last autosave 03:22:11, so the main thread was alive then; Windows recorded AppHangB1 at 03:22:50. No panic, no dump, no GPU reset in the System log. A show with about 45 sources was open, companion on with speech, two controllers, one switched off at 03:15. Two things were mended from it: controller commands no longer block the frame loop on the helper's pipe (a possible cause, not shown to be this one), and a frame that goes on for 5 s now logs 'lumap has stopped answering: ... in <part>'. A hang inside the graphics driver after the frame is not covered by that line. Next: when it happens again, read that line first. Done: the part is known and mended, or it has not come back in a month of use.

Note (2026-12-15, angry-hermann): The new log line caught seven freezes of 5 to 6 s between 12:41 and 12:46 UTC, all in the part then called "the show (sources, controllers, cues, music)". Seven workers were building lumap on the same laptop at the time, Windows could not start a service of its own within 30 s at 12:43, and the whole computer went down without a crash code at about 12:46. So those freezes are most likely the processor being taken from the 26 generators this show draws on the frame loop, not proven. It is not shown to be the same freeze as the first one. That part is now eight named steps, and a step over 2 s is logged with its length and the slowest content. Ruled out for those seven: the action camera (its stream had ended at 12:05 and the show has no camera content) and the Wi-Fi (joined until the restart).

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/controllers.md` -- controller pairing, roles, and room location.
  - `docs/rig/sticks-and-rumble.md` -- stick calibration and haptic feedback.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-freeze-after-telling-the-companion.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-21, claude/lumap-todos-1f7576): 2026-12-21: cause still unknown. The frame after a message to the companion now has parts of its own (the answer and its voice; saving what the Co-Pilot spent) and the 5 s freeze line ends with the four parts the frame came through, so the next freeze on the rig names where it hung. Lead, unproven: WindowsSpeaker::say (lumap-sources voice.rs about 368-393) starts the speech helper and does a blocking write and flush to its stdin on the frame thread; the mend would be a writer thread with try_send as in gamepad/mod.rs.

Note (2026-12-22, lumap-todos): 2026-12-22: the code is in PR 65; held only because the lead time of the freeze can be checked on the real rig alone (phone webcam frozen while the companion speaks).
