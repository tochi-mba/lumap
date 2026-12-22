---
id: night-waking-never-jumps-after-a-stalled-frame
title: Waking from asleep eases in even when a frame stalled
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/ambient_night.rs]
depends: [night-a-restart-does-not-wake-the-room]
added: 2026-12-22
---
Found 2026-12-22 by reading, not run. In Editor::tick_night_mode (crates/lumap-session/src/state/ambient_night.rs, line 533, 'dt / rt.wake_fade_secs()') the fall of sleep_fade uses the whole time since the last frame, so a room woken after a stall of two seconds or more goes from black to its full level in one frame. The dark start's lift is already held to half a second a frame (tick_presence_lift in night_kept.rs). Done looks like: the same cap of 0.5 s of fade per frame here; a test that wakes the room after a stalled frame and sees it part lit; tests that step over the fade in one long tick are rewritten to step in frames and keep their end-state assertions.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
