---
id: new-word-widgets-start-with-nothing-made-up
title: A new weather, note, to-do or quote widget starts empty, not with a sample
status: open
priority: 1
area: library
files: [crates/lumap-core/src/project/widget.rs, crates/lumap-sources/src/showcase.rs, crates/lumap-app/src/editor/panels/steps/ambient_widgets.rs, crates/lumap-sources/src/widget/tests.rs]
depends: []
added: 2026-12-22
---
Split from words-on-the-wall-tell-the-truth (2026-12-22), read from the code, not run. That change made
the drawing honest when there are no words; this one is where the made-up words come from.

`WidgetConfig::preset` (crates/lumap-core/src/project/widget.rs) gives a new widget sample words, and
the wall draws them as if somebody had written them: weather "14 C Clear sky" with six hourly
temperatures, note "Dinner at eight. Back soon!", to-do "[x] Scan wall / [ ] Check edge focus /
[ ] Go live", and five quotes. A guest believes the weather.

Done looks like:
- A new weather widget draws no temperature and no sky until a real reading arrives or somebody
  types one. A test renders one with no reading and finds no digits in its text.
- Quote, note and to-do: a new one has no lines and draws nothing below its title. A test per kind.
- A sample is allowed only on the Library tile, where it is clearly a picture of the widget:
  `widget_sample` in showcase.rs already fills in a to-do list and an empty note; add the weather and
  the quote there. The widget gallery (ambient_widgets.rs, `preview_frame(&cfg, 288, 180)`) draws the
  preset itself and does not go through showcase.rs, so its pictures of these four go blank unless it does.
- Saved shows keep their words (`text` is in the file; do not touch `default_text`, the words of an
  old file with no `text`, without saying what happens to them).
- Shows saved by the first versions (12 and 13 December 2026) hold two older samples: the note "Write a
  quick note from Phone Remote" and the weather "14 C (a middle dot) Clear local sky (offline)". They, and today's
  samples in shows saved since, are still drawn after this: decide whether to clear them on opening.
  The to-do sample has never had other words.
- Then the sample check in `todo_words` (crates/lumap-sources/src/widget/words.rs) has no more to
  guard, except for old shows that saved the sample: keep it or say why not.

Tests that use the preset words and must be given their own: `todays_quote_turns_over_at_local_midnight`
and `typed_weather_reads_temperature_sky_and_hours` in crates/lumap-sources/src/widget/tests.rs. Look
also at everything that calls `preset(` for these kinds: the room recipes put the quote in a room.

## Docs & ADRs to update

docs/design/widgets.md; CHANGELOG under Fixed.
