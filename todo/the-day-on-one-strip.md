---
id: the-day-on-one-strip
title: The day on one strip: sun, scenes, automations and quiet hours to drag and preview
status: open
priority: 3
area: ambient
files: [crates/lumap-core/src/project/ambient_ops.rs, crates/lumap-app/src/editor/panels/steps/ambient_sections.rs]
depends: [room-clock-never-stops, between-shows-is-black]
added: 2026-12-15
---
The plan: The day on one strip.

**What:** The whole day as a band: sun, scenes, automations, quiet hours, now.
**Why the user would notice:** They can see tonight at a glance and drag to look at it.
**How:** 24 hours drawn left to right with sunrise and sunset, one row of pieces, and a pin for
each timed automation. Drag an edge to change when something starts. Drag the marker to see the
room at that hour, on the editor's picture only. Changes of part cross over a few minutes instead
of at once (a setting, 5 min at first, and the sound's fade matched to it).
**Files:** new `panels/steps/ambient/day_strip.rs`; `core/project/ambient_ops.rs` (two sets of
pieces crossing); `ambient_sections.rs` loses *Preview an hour* and the sun row.
**Needs:** `room-clock-never-stops`, `between-shows-is-black`.
**Risk and fallback:** Two looks at once cost more to draw: cross by stepping if the frame is
already slow. In a narrow panel the strip keeps the marker and the next change and scrolls.
**Done when:** A test that halfway through a change both scenes are at half and the total light
never jumps; UI tests with names for every pin and the keyboard (arrows move the marker). Visible:
the strip.
**Size:** medium. **Value:** 4. **Sure:** 4.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.
