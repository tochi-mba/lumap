# automations-the-dead-wifi-card-goes

Written, not built or run.

## Files changed

- `crates/lumap-core/src/rules/suggest_cards.rs`: `wifi_lost_card` is gone.
- `crates/lumap-core/src/rules/suggest.rs`: `has_wifi` is gone; one new test.
- `crates/lumap-core/src/rules/presets.rs`: `PresetNeed::Wifi` and the ready-made sentence that
  needed it are gone.
- `crates/lumap-app/src/editor/ui_tests/game_tests.rs`: one new test, beside the other test of the
  **Automations** card.
- `tryout/room-runs-for-a-week.md`: no longer says the idea is there.

The trigger *Wi-Fi lost* and the show file's format are untouched.

## Tests written

- `no_idea_is_about_wi_fi_and_the_others_keep_their_order`:
  `cargo nextest run -p lumap-core no_idea_is_about_wi_fi`
- `more_ideas_holds_nothing_about_wi_fi_status`:
  `cargo nextest run -p lumap-app more_ideas_holds_nothing`

Already there and to be run again, for what must stay:

- A rule made by hand still fires: `cargo nextest run -p lumap-session battery_and_wifi_fire`
- A saved show keeps such a rule (the starter rules it saves and loads hold one):
  `cargo nextest run -p lumap-core all_presets_round_trip`

## To check by hand in the app

**Ambient**, **Automations**, *More ideas*: nothing about Wi-Fi, and the smart home idea follows the
music one. **+ Blank rule**, then *Change*: *Wi-Fi lost* is still among the triggers.

## To check on the real rig

Step 5 of `tryout/room-runs-for-a-week.md`: a rule made by hand with *Wi-Fi lost* still puts its
notice on the wall.

## Least sure of

- That one click and 26 frames open *More ideas* far enough for its rows to be in the
  accessibility tree. The test first looks for two other ideas there, so it fails loudly if not.
- The starter rule `wifi_lost_toast` in `presets.rs` stays. It is not the idea on screen: only the
  lab can add it by its id, it makes a rule with the trigger that stays, and it works. It now has
  no entry in `PRESET_META`; nothing outside `presets.rs` calls `preset_meta` or reads that list.

## Left on the to-do

- **Needed in the same merge**: delete these three lines from `docs/ordinary-names.txt` (held by
  the first crew, so not edited here): `When Wi-Fi drops`, `When Wi-Fi drops, show a wall notice`
  and `Wi-Fi status` (2401, 2402 and 2421 at `8f95c5cd`). Nothing on a page or a screen says them
  now, and `problems` in `xtask/src/site_docs/names.rs` reports a listed name that is gone, so
  `cargo xtask check-site-docs` fails until they are deleted. `Wi-Fi is down`, `Wi-Fi lost` and
  `Wi-Fi lost -> Wall notice` stay: they are still in the code.
- `docs/reference/whats-new/0-16.md` has no 0.16.1 heading yet and was not touched. The lead
  decides whether so small a removal belongs there.

## Changelog line

**Automations** no longer lists the ready-made idea *When Wi-Fi drops*, which said it needed Wi-Fi
status on every computer and could never be used; the trigger *Wi-Fi lost* stays.

## Second reading

Read by a second agent on 2026-12-22, by eye and with small scripts. Nothing was built or run but
`rustfmt --check` on the four Rust files (clean) and `python scripts/todo.py check` (clean).

Checked, and right:

- **Users of what went.** No crate, test, page script or guide names `wifi_lost_card`, `has_wifi` or
  `PresetNeed::Wifi` any more. The two matches on `PresetNeed` (`lacking_label`, `satisfies`) name
  its eight remaining kinds, and the only full `RoomCapabilities` literals (`from_project` and one
  test) are right. No import is left over: the music card and others still use each one.
- **Old files.** `PresetNeed`, `PresetMeta`, `RoomCapabilities` and `SuggestionCard` have no serde and
  are never saved. A show saves whole `Rule`s, whose `id` is free text that loading does not look
  up among starters or cards, and whose trigger `WifiLost` is untouched. The card could never be
  kept, as an idea that lacks something has no **Keep it**. An old show opens as before.
- **`wifi_lost_toast` without an entry.** `preset_meta` returns an `Option` and nothing in the
  workspace calls it; nothing reads `PRESET_META` but it. `Rule::presets()` is listed by the lab
  (id and name only) and by one core test, which still expects 14. Nothing can panic.
- **The core test.** With the demo show the first four cards need nothing the show lacks and fill the
  four places, so the list is the order of `all_cards`, then the smart home card: the eleven ids
  written. It fails on the old code, which had `wifi_lost` before `smart_home_sunset`.
- **The window test.** It drives the whole window through **Ambient** and a real click. An idea that
  lacks something is drawn only inside *More ideas*, so a fold that stays shut fails at the first
  assertion. "Needs a camera" also matches "Needs a camera motion zone", which does no harm.
  On the old code the last two assertions fail.
- **The names list.** Comparing the string literals the check reads, before and after: of the names
  in `docs/ordinary-names.txt`, exactly `When Wi-Fi drops`, `When Wi-Fi drops, show a wall notice` and
  `Wi-Fi status` are gone, and no page has them (`plans/` is left out by `docs/nav.json`).
  `Wi-Fi is down` and `Wi-Fi lost -> Wall notice` stay (`presets.rs`), `Wi-Fi lost` stays
  (`rules/mod.rs`), and `Response`, which the card also used, stays (the notification card has it).

Fixed: nothing in the code.

Not confirmed: that it compiles, and that the fold is open three frames after the click. The test
above it in the file opens *Connect other things* the same way.

The lane should watch: the three lines must leave `docs/ordinary-names.txt` in the same merge, found
by their text, as line numbers move; else `cargo xtask check-site-docs` fails.

Verdict: ready for the lane
