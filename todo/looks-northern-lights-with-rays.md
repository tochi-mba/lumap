---
id: looks-northern-lights-with-rays
title: Northern lights are rays with a soft limit, and never clip to blobs
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/nature.rs, crates/lumap-sources/src/generator/hearth.rs]
depends: []
added: 2026-12-22
---
"Northern lights" (`GeneratorKind::Aurora`, in `nature.rs`) clips to flat blobs. Draw rays, with a soft limit on brightness so it never clips. A copy of its maths found up to 19 % of the picture held at full level (12 % at 10 s, none at 20 s, 19 % at 30 s, 11 % at 60 s, tint white): it comes and goes, it does not start at 20 s as was first written.

Done: a test that the northern lights never reach full level in 60 s; it fits a surface of 1:2, 1:1 and 4:1.

- Quiet it is safe today (2 or 3 rises in a second at speed 10); with a hostile pulse it is not (15).
- `tests/golden/cases/looks.lumap.toml` shows it, so `tests/golden/looks.main.png` changes: regenerate it and look at it.
- `water_fire_and_sky_are_black_where_nothing_burns_or_shines` pins its black top and bottom rows and its violet and green.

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
