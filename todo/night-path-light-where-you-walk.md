---
id: night-path-light-where-you-walk
title: You choose which surfaces the Path Light lights
status: open
priority: 3
area: ambient
files: [crates/lumap-core/src/bedside_dock.rs, crates/lumap-session/src/state/bedside_dock.rs, crates/lumap-core/src/rules/mod.rs, docs/ambient/day-parts.md]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** The rule action `PathLight` in `rules/mod.rs` already holds a list of surfaces; `PathLightConfig` for the bedside is in `core/bedside_dock.rs`. No control to choose surfaces was found on the bedside screen, and `docs/ambient/day-parts.md` says choosing them "is planned".

**What a person meets.** They get up at night and the glow comes over the wall by the bed, not on the floor to the door.

**Done looks like.** The bedside screen and the automation's card both let a person tick surfaces, and only those glow. With none ticked it does what it does today. A surface that was deleted is skipped without an error. A kittest ticks *Floor*, fires the Path Light, and finds warm light there and nowhere else.

**UI/UX.** *Light these*, a list of tick boxes named by surface, with "Everything mapped" when none is ticked. *Try it* shows it for a few seconds. On the phone's bedside screen the same list, read by a screen reader as tick boxes. On the wall: dim warm amber only, never a white, never words, no sudden jump in brightness. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** D1: beam dimming goes before it when somebody stands in the beam.

## Docs & ADRs to update

- `docs/ambient/day-parts.md`, the card bedside-dock-winddown-focus-and-pins.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, lane-text): Second reading 2026-12-22 (crew 3's readers; read, not run): there is no automation's card for the stand-up light today. The rule is written, but no control in the app adds it (`all_cards`, core rules/suggest_cards.rs 14, has none); the step editor for a Path Light in a rule built by hand exists (panels/steps/rules_actions.rs 224) and passes over the list of surfaces. The card is night-stand-up-light-can-be-added; the ticks for surfaces stay here.
