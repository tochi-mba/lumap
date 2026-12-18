---
id: spatial-memory-pins
title: Leave sticky notes, voice reminders and timers anchored to any real spot on your walls
status: open
priority: 3
area: companion
files: [crates/lumap-core/src/project/mod.rs, crates/lumap-session/src/state/companion_runtime.rs, crates/lumap-sources/src/widget/mod.rs, crates/lumap-control/src/web/mod.rs, crates/lumap-app/src/editor/panels/steps/companion_ui.rs]
depends: [companion-knows-this-room, point-with-the-controller]
added: 2026-12-17
---
Once lumap knows where objects sit on walls (light switches, front door, desk, wardrobe) and users can point at a wall or speak to the companion, the room itself can hold lightweight contextual notes instead of a phone or monitor.

The plan: SafeMap-placed spatial pins anchored to mapped wall coordinates and woke by zones.

**What:** Let a user leave a short sticky note, reminder, checklist item, or countdown timer anchored to a specific spot on a mapped surface ("Grab keys / umbrella" beside the front door handle, studio TODO list in the desk corner, laundry timer by the hallway).

**Why the user would notice:** Walk past the front door and a small quiet reminder gently brightens beside the door handle; tap/hold or tell the companion "got it" to dismiss it.

**How:**
1. Store spatial memory pins in `.lumap.toml` (`crates/lumap-core/src/project/mod.rs`, `#[serde(default)]` without bumping `SCHEMA_VERSION`): `id`, `surface_id`, `[u, v]` anchor, optional `zone` gate, `text`, optional timer/recurrence, and creation timestamp.
2. Snap new pins using SafeMap (`lumap-core/src/companion/safe_map.rs`) so placed text nudges clear of light switches, doorknobs, dark shadows, and clutter.
3. Support three natural creation paths: point with controller (`point-with-the-controller`) / tap on phone remote (`lumap-control/src/web/mod.rs`), or ask the companion using room nouns (`companion-knows-this-room`).
4. Keep pins dimmed (or hidden during active shows) until someone enters the pin's zone; dismiss via hold/tap button, phone remote, or companion confirmation.

**Files:** `lumap-core/src/project/mod.rs`, `lumap-session/src/state/companion_runtime.rs`, `lumap-sources/src/widget/mod.rs`, `lumap-control/src/web/mod.rs`, `lumap-app/src/editor/panels/steps/companion_ui.rs`.

**Needs:** `companion-knows-this-room`, `point-with-the-controller`.

**Done when:** Unit tests verify: (a) `.lumap.toml` round-trips pins with `#[serde(default)]`; (b) SafeMap nudges a pin away from an unsafe obstacle cell onto the nearest readable spot; (c) pin stays dim outside its zone and brightens on zone entry; (d) dismissal removes/completes the pin cleanly.
