---
id: looks-cherry-blossoms-from-a-branch
title: Cherry blossoms are petals you can see, falling from a branch
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/seasonal.rs]
depends: []
added: 2026-12-22
---
"Cherry blossoms" (`GeneratorKind::CherryDrift`, `petals` in `seasonal.rs`): the petals are rice grains, half a petal at most 0.026 of the picture's short side (7 pixels of 256) and most far smaller. Draw bigger petals that fall from a branch.

Done: a test that a petal is at least a set number of pixels across; a branch is there and the petals start at it; it fits a surface of 1:2, 1:1 and 4:1.

- It is handed the pulse already, and today a beat swells every petal by a quarter at once: bigger petals make that a bigger change of light, so soften it.
- `petals_and_lanterns_come_round_out_of_sight` works out by hand how far a petal reaches against `WRAP`; `each_lights_its_shapes_on_black_and_ends_in_black_at_any_shape` wants more than half the picture black.
- No golden shows it.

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
