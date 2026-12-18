---
id: follower-slots-and-zone-overrides
title: Follower slots move a screen or companion across walls, and zone overrides snap it into a layout
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/project/mod.rs, crates/lumap-session/src/state/ambient.rs, crates/lumap-session/src/state/mod.rs, crates/lumap-control/src/web/mod.rs, crates/lumap-app/src/editor/panels/steps/ambient.rs, crates/lumap-app/src/editor/panels/steps/rules_actions.rs]
depends: []
added: 2026-12-17
---
Right now surfaces are wired statically or toggled one rule at a time. A user who wants one workspace, companion, video, or extra screen to follow them smoothly between walls (while snapping into a full multi-surface desk or bed layout in certain zones) has to duplicate sources and build brittle cue matrices.

The plan: Persistent logical follower slots plus per-zone layout overrides.

**What:** Give lumap named Follower slots (for example `primary` and `companion`, plus user-created slots) backed by a single live source, extra screen, or companion state. When you move through the room, each follower smoothly crossfades (300-500 ms) onto the best visible surface without restarting playback or resetting companion state. Entering a zone with overrides snaps followers to pinned walls and wakes zone-only surfaces; leaving returns to follow-me mode.

**Why the user would notice:** Walking from desk to kitchen to couch carries your active screen and companion cleanly across the walls around you, while sitting at the desk automatically expands into a multi-monitor workstation and lying in bed pins it to the foot-of-bed wall.

**How:**
1. Store optional follower slots and per-zone override rules in `.lumap.toml` (`crates/lumap-core/src/project/mod.rs`) using `#[serde(default)]` (`pin_followers`, `activate_surfaces`, dwell/hysteresis tuning) without bumping `SCHEMA_VERSION`.
2. Route follower slot opacity smoothly over 300-500 ms between surfaces in `crates/lumap-session/src/state/ambient.rs`, keeping the underlying `SourceKind`, extra display capture, or companion conversation instance intact across transitions.
3. Add a global **"Pin here"** override toggle (editor panel, phone remote in `lumap-control`, Vision/control OSC `/lumap/follower/<id>/pin`, and companion intent) so rolling over in bed or glancing aside never pulls the display onto another wall while pinned.
4. Keep beginners dead-simple: creating a single Follower slot works immediately across any mapped surfaces without writing zone rules.

**Files:** `lumap-core/src/project/mod.rs`, `lumap-session/src/state/{mod.rs,ambient.rs}`, `lumap-control/src/web/mod.rs`, `lumap-app/src/editor/panels/steps/{ambient.rs,rules_actions.rs}`.

**Needs:** Nothing new; works with existing camera zones today and upgrades automatically when `pick-the-wall-you-are-looking-at` lands.

**Done when:** Unit tests verify: (a) entering and leaving desk/kitchen/bed zone presets transitions surfaces smoothly over 300-500 ms without restarting the underlying source; (b) **Pin here** locks the follower on its surface across zone transitions until unpinned; (c) `.lumap.toml` round-trips follower and zone-override fields via `#[serde(default)]` with existing project files unaffected.
