---
id: night-stand-up-light-can-be-added
title: The night stand-up light the guide promises can be added from Automations
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/rules/suggest_cards.rs, crates/lumap-core/src/rules/suggest.rs, crates/lumap-core/src/rules/presets.rs, crates/lumap-core/src/bedside_dock.rs, crates/lumap-session/src/state/bedside_dock.rs, crates/lumap-session/src/state/ambient_night.rs, docs/ambient/automations.md, docs/ambient/day-parts.md]
depends: [night-a-restart-does-not-wake-the-room]
added: 2026-12-22
---
Found 2026-12-22 by the second readers of crew 3's changes; checked by reading the code then, nothing was run.

**What is true today.** The rule *Night stand-up path light* is written (`night_standup_path_light_preset`, `crates/lumap-core/src/bedside_dock.rs` 299) and is in the list of ready-made rules (`rules/presets.rs` 150), but nobody can add it in the app:
- the cards in Automations come from `all_cards` (`rules/suggest_cards.rs` 14), and none of them is this one;
- `add_night_standup_path_light_preset` (`state/bedside_dock.rs` 209) and `trigger_standup_path_light_if_asleep` (`state/ambient_night.rs` 375) are called only by tests;
- `PRESET_META`, which holds its sentence, is read by nothing outside its own file;
- only the developers' lab can add a rule by its preset name (`editor/lab/game.rs` 148).
The guide says otherwise: `docs/ambient/automations.md` 254 calls it a "One-click dark-hours blueprint", and `docs/ambient/day-parts.md` 69 says it brings the light up when someone gets up.

**What a person meets.** They read that a soft light comes on when they get up at night, open Automations, and find nothing by that name. *+ Blank rule* can be built into something like it by somebody who knows how.

**Done looks like.** A card in Automations, beside the night schedule one, "When someone gets up at night, light the way softly", with a camera zone to choose when the show has one, and the honest note (`NIGHT_STANDUP_HONEST_NOTE`) under it that an ordinary camera sees little in the dark. Without a camera it is among the ideas that say what they need. Kept, it makes the rule that exists; there is one builder of that rule, and what has no caller after this is deleted. It does not fire by day, nor over a live show, nor under Blackout. It fires only when *Movement wakes the room at night* is on, the switch `night-a-restart-does-not-wake-the-room` brings; when that is off the card says so and offers it.

**How it is proved.** A UI test opens Automations with a made-up camera, presses the card by its name and finds the rule in the show. A session test keeps the rule the same way, puts the room to sleep, feeds a person appearing through the presence path (not by calling the trigger), and finds a warm glow no brighter than the Path Light's cap; the same by day, live, under Blackout and with the switch off finds none.

**UI/UX.** Plain words, no "blueprint" and no "preset". On the wall: dim, warm, fading in, never a white, never words. Which surfaces it lights is `night-path-light-where-you-walk`, not this task.

**Dangerous kind: yes** (light and people: it lights a dark bedroom by itself). D1 holds: beam dimming goes before it. Build it, run it, have it read by somebody who did not write it, and write a try-out card: what a real camera sees in a dark room is not known.

## Docs & ADRs to update

- `docs/ambient/automations.md` and `docs/ambient/day-parts.md`: where the card is and what it needs. If this task waits, take the promise out of both pages now.
- `docs/ordinary-names.txt` for the card's words, `CHANGELOG.md`, and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- `tryout/`: a card for a real night in a real bedroom.
- ADR: none expected.
