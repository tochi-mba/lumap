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
