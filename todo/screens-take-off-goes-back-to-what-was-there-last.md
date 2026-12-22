---
id: screens-take-off-goes-back-to-what-was-there-last
title: Take off puts back what the surface showed last, not what it showed the first time
status: open
priority: 3
area: sources
files: [crates/lumap-session/src/state/screens.rs]
depends: []
added: 2026-12-22
---
Found on 2026-12-22 by reading the code; nothing was run.

**What is true today.** `put_screen_over` in `state/screens.rs` (behind `put_screen_on_surfaces`) notes what a surface showed in `ScreensState::previous_sources` with `entry(..).or_insert_with(..)`. Nothing removes or replaces an entry: `take_off_screen` only reads it, and Undo does not touch it. So the first note about a surface stands until another show is opened.

**What a person meets.** A surface shows A. They share a window on it and take it off: A is back. They put picture B on it, share a window again and press **Take off**: A comes back, not B, and the status line says "Taken off: it is as it was before."

**Done looks like.** Take off puts back what the surface showed just before the screen that is taken off, with its fit. When a screen is put over another screen, what was there before both is kept, so Take off never leads to a dead screen. A test does the steps above and finds B; another puts a screen over a screen and finds the picture from before both. Undo of Take off still brings the screen back in one step.

**UI/UX.** No new control. Nothing of this is ever drawn on the projector.

**Owner decision.** none known.

## Docs & ADRs to update

- `docs/design/screens.md`, if its words on Take off change.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5).
- ADR: none expected.
