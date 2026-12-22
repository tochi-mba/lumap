---
id: looks-campfire-with-tongues-and-sparks
title: Campfire has tongues of flame and rising sparks, not an orange fog bank
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/nature.rs, crates/lumap-sources/src/generator/hearth.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/flashing.rs, crates/lumap-sources/src/generator/flash_tests.rs]
depends: []
added: 2026-12-22
---
"Campfire" (`GeneratorKind::Fire`, in `nature.rs`) is an orange fog bank. Draw tongues of flame and rising sparks (`spark` in `hearth.rs` can be reused). Its tint kills the heat: in `LOOKS` (`crates/lumap-core/src/looks.rs`) use 1, 0.92, 0.8 in place of 1, 0.45, 0.1. A saved show keeps the tint it was saved with.

Done: a test on the drawn frames that the fire has separate bright tongues and sparks above them; it fits a surface of 1:2, 1:1 and 4:1 with nothing stretched or cut.

Decide first (why it was not done with the candle):
- Today's fire is not safe by how it is drawn: a copy of its maths counted 4 rises in a second at speed 3, the speed it is held to, with no music, and 15 with a hostile pulse. Only the arm for it in `project/flashing.rs` (1.0 a second at speed 1, so held at speed 3) limits it.
- Two tests pin that it flashes: `drawn_as_fast_as_they_are_set_these_would_flash_too_often` (`flash_tests.rs`: more than 3 a second drawn at speed 8) and `a_look_that_flashes_says_so_and_names_the_speed_it_is_held_to` (`flashing.rs`). A fire safe at speed 10 by its drawing must leave the first list; then the arm, its warning and the second pin go too. That is a change to a safety rule: it needs a reviewer who did not write it.
- `tests/golden/cases/looks.lumap.toml` shows it, so `tests/golden/looks.main.png` changes: regenerate it and look at it.
- The show maker uses it twice (`FIRE` and `HEARTH` in `crates/lumap-core/src/autoshow/looks.rs`); `HEARTH` is the slow bed of flame of the Candlelight scene, and must still read as one.

Shared by the four looks that were one to-do with Candlelight (`looks-fire-water-and-sky`, done first):
- The names on the tiles, the categories, the settings ("Speed", "Tint", "Move with the music", the dial), the kind's word in a show file and the OSC addresses stay as they are. An old show opens with the same look, drawn better: say so in the `CHANGELOG.md` line. No new control.
- Safety, by how it is drawn: at speed 10 and -10, with the pulse set to any value on every frame and any tint, no point rises by a tenth of full light more than three times in a second; nothing pure white. `hearth/candle_tests.rs` in `crates/lumap-sources/src/generator/` counts this for the candle: copy that test.
- A look drawn in `nature.rs` is dimmed whole by the music (`AudioPulse::pump`, up to 30 %), which a bright look cannot survive with a hostile pulse. The candle was moved to `hearth.rs` (its own file `hearth/candle.rs`), where a look is handed the pulse and can answer softly. Do the same here.
- Not dimmer than today: compare the mean light of old and new.
- Cost: a look is drawn at about 256 by 256 pixels in the shape of its surface (`size_for`), not at 1920x1080. `generator_costs` (ignored, `generator/mod.rs`) before and after, 8 ms a frame at most; `no_generator_costs_many_times_what_the_others_do` stays green.
- The tests in `generator/wall_tests.rs` that name the look must pass, changed only where the old picture was the fault, with a comment that says why.
- Look at the pictures: the ignored test `render_look_previews` (`generator/looks.rs`) writes `docs/images/looks/<kind>.png`; commit the image.

## Docs & ADRs to update

- `docs/design/looks.md` (the look's line), then `cargo xtask docs`; `CHANGELOG.md`; the blurb in `crates/lumap-core/src/looks.rs` if it no longer says what is drawn. ADR: none expected.
