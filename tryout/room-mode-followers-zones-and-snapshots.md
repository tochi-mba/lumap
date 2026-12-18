---
id: room-mode-followers-zones-and-snapshots
title: Room Mode followers, zone overrides, Atmospheres snapshots, Day strip, and held automations
status: untested
priority: 1
area: ambient
gear: [projector]
session: overnight-ambient
todos: [follower-slots-and-zone-overrides, room-snapshots-save-and-recall-layouts, the-day-on-one-strip, automations-that-end-and-catch-up]
added: 2026-12-18
last_tested: ""
---

## Setup

- Connect the projector to a room with at least two zones (e.g. *Desk* and *Bed* or *Kitchen*) and open **Ambient** ("Room Mode").
- Confirm `ambient-room.toml` persists changes across restarts.

## Steps to try

1. Click **Add Follower** and test switching a piece between *Pinned here* and *Following*; verify zone layouts (*Desk*, *Kitchen*, *Bed*) crossfade over `300-500 ms`.
2. Arrange a favorite layout and save two **Atmospheres** (*Work mode* and *Movie night*); recall each from Desktop and Phone Remote to inspect the `400 ms` crossfade.
3. Open **Ambient -> Timing, style & daylight** and inspect the interactive 24-hour **Day strip**: check local sunrise/sunset markers, drag day-part/piece spans, adjust Wind-down / Sunrise Wake edges, and click-to-preview scrub without mutating live automations.
4. Create an automation rule with an **end time** and overlapping LIFO hold, trigger a manual override, and test startup **catch-up** policies.

## What good looks like

- Follower zones and Atmospheres crossfade smoothly (`300-500 ms`) with zero abrupt black flashes, and persist cleanly in `ambient-room.toml` after restarting lumap.
- Scrubbing the **Day strip** previews the hour visually while leaving live room state untouched once preview ends.
- Overlapping automations unwind cleanly in LIFO order when an end time expires, and manual overrides are protected until released.

## Edge cases to poke

- Drag a piece span across midnight (`23:00 -> 02:00`) on the **Day strip** and verify wrap-around rendering and firing.
- Trigger two overlapping held rules (`Try it` / real trigger), end the top rule early, and confirm the underlying held rule restores accurately.
- Restart lumap 5 minutes after a missed scheduled automation under each catch-up policy (*Catch up*, *Skip*).
