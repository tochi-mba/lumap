---
id: overhaul-p5-rules-triggers-visual-builder
title: Wire all 7 missing RuleTriggers, fix FlashSurface/ShowSurface, and build When/And-If/Then Trace UI
status: open
priority: 2
area: rules
files: [crates/lumap-core/src/rules/mod.rs, crates/lumap-core/src/rules/presets.rs, crates/lumap-app/src/editor/state/rules.rs, crates/lumap-app/src/editor/panels/steps/rules_ui.rs, crates/lumap-app/src/editor/panels/steps/rules_pickers.rs, crates/lumap-app/src/editor/state/keep.rs]
depends: [overhaul-p5-presence-manual-override, overhaul-p5-unified-notices-widgets]
added: 2026-12-12
---
Make every IFTTT trigger and action actually work at runtime and redesign Rules as self-explaining recipe cards.

What & Why:
- 7 of 14 `RuleTrigger`s (`SunEvent`, `Schedule`, `BatteryLow`, `WifiLost`, `RoomEmpty`, `MusicChanged`, `ProjectorMoved`) are NEVER emitted in runtime (`Sunset -> Evening`, `Fri 9pm`, `Battery`, and `Empty -> Blackout` starter recipes never fire!); `DayPart` ignores `SunSchedule::Solar`; `FlashSurface` only flashes controller LEDs instead of the mapped projector surface; `ShowSurface` cannot toggle Ambient pieces; starter recipes hardcode fake `"hallway"`/`"status"`/`"mix"` IDs; `keep.rs` doesn't save live rule edits in Show Mode; `rules_ui.rs` hides triggers behind flat forms and exposes no `RuleAction::AmbientPreset`/`StylePack` or execution trace.

Changes:
1. Emit all 7 missing triggers from real solar/clock/battery/wifi/presence/jukebox/drift monitors; sync `DayPart` with `SunSchedule::Solar`; add `Presence`/`RoomActive` triggers and `AmbientPreset`/`StylePack`/`AmbientPieceVisible`/`CreatureAct` actions; persist live rule edits in `keep.rs`.
2. Fix `RuleAction::FlashSurface` to render an actual timed bright overlay pulse onto the surface quad in `outputs.rs`/`scene.rs`; auto-remap starter recipe targets to existing project surfaces/cues/zones on add (warning on missing target).
3. Move Automations (`Routines`) alongside `Ambient` Studio; build categorized Blueprint recipe picker, visual 3-lane `WHEN -> AND IF -> THEN DO` sentence cards, inline cooldown chips, full `Param` (`Bool`/`Text`) & `MusicChanged` editors, and a 1-line Live Trace debugger (`"Fired 2m ago"` / `"Blocked: After sunset false"`).

Done looks like:
- Tests firing every single one of the 14 `RuleTrigger` variants, proving `FlashSurface` lights target surface pixels, `keep.rs` persists live rules, and the Trace view accurately reports passed/blocked conditions.
