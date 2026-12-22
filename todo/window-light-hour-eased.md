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
Found while making Window light larger (looks-walls-doors-and-windows). Its dial holds an hour of the day, and every step of a drag moves the patch at once. A look is drawn from one instant and cannot ease that itself. In a copy of the drawing maths, a whole day dragged in twenty steps in one second passed three rises in about one drag in fifty (four, in about one lit place in 10,000), at speed 1 as at speed 10. An hour sent to and fro is worse: 10 and 14 o'clock in turn every tenth of a second gave five rises over 8 % of the picture, 7 and 17 six over 14 %.

The general cure is two other to-dos: looks-are-told-an-eased-dial-and-hour (GeneratorSource, crates/lumap-sources/src/generator/mod.rs, hands every look a dial and an hour that never jump) and held-hour-changes-are-never-a-flash (the lab's held hour). Do those first. What this one adds is what they do not say for Window light: ease the HOUR that is drawn, not its dial, because the dial's 0 means the clock and an eased dial leaving 0 would cut to midnight; go the short way round midnight, also when the dial returns to 0; and a steady rate alone is not enough. In the copy an hour that follows at a day in 4 s, sent to and fro, still gave seven rises, and at a day in 8 s six. Taking a new hour to go to at most once a second and following at a day in 8 s gave three at most in 60 tries (at a day in 4 s, four). Then the car's light (CAR_GAIN in crates/lumap-sources/src/generator/window.rs, 0.17, was 0.5) may be raised again if a count allows it.

Done looks like: a test through GeneratorSource that drags the dial end to end in twenty steps in a second, and sends it to and fro between two hours every few pictures, from many hours and moments, at speed 1, 10 and -10, and finds no pixel that rises by a tenth of full light more than three times in any second; one that a held hour is reached and then drawn exactly.

## Docs & ADRs to update

- docs/design/library.md where it says what Time of day does; CHANGELOG.md.
