---
id: window-light-hour-eased
title: Window light: an hour dragged or sent by a cue glides instead of jumping
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/generator/window.rs]
depends: []
added: 2026-12-22
---
Found while making Window light larger (looks-walls-doors-and-windows). Its dial holds an hour of the day, and every step of a drag moves the patch at once. A look is drawn from one instant and cannot ease that itself. In a copy of the drawing maths, a whole day dragged in one second at speed 10 brightened about one lit place in 100,000 a fourth time in that second (never a fifth); all the rest stayed at three or under. The sure cure is in GeneratorSource (crates/lumap-sources/src/generator/mod.rs): keep the hour that is drawn beside the hour that is set, and let it follow at no more than a day in about four seconds, the short way round midnight, also when the dial goes to 0 and back to the clock. Then the car's light (CAR_GAIN in crates/lumap-sources/src/generator/window.rs, 0.17, was 0.5) may be raised again if a count allows it.

Done looks like: a test through GeneratorSource that drags the dial end to end in twenty steps in a second, from many moments, at speed 10 and -10, and finds no pixel that rises by a tenth of full light more than three times in any second; one that a held hour is reached and then drawn exactly.

## Docs & ADRs to update

- docs/design/library.md where it says what Time of day does; CHANGELOG.md.
