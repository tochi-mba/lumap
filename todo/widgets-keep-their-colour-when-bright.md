---
id: widgets-keep-their-colour-when-bright
title: A bright widget keeps its hue: the colour limiter lowers light, never colour
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/status/canvas.rs]
depends: [widgets-skip-letters-the-font-lacks]
added: 2026-12-22
---
Split out of widgets-drawn-for-the-wall on 2026-12-22 (that one gave widgets their surface's shape and the kept still layer). Lines checked against the code that day; nothing was run.

The limiter today is squeeze (crates/lumap-sources/src/status/canvas.rs:658), called on each channel by itself in write_frame_into (line 629): above three quarters the strongest channel is held back and the others go on, so a bright gold turns pale. Work out one factor from the strongest channel and use it on all three.

This is a light kind of change (the white cap) and is not written first: it is built, tested and read by a second agent before it lands. The canvas is shared with the clocks, Device status, Now playing and others: look at all of them before and after. No full-white panels: the limiter caps the light, and the 0.88 peak of a widget stays.

Done looks like: a test that the limiter keeps the hue (same hue angle, lower light) for a strong gold, a strong blue and light added over light; a test that nothing gets brighter than it was in its strongest channel. No golden image changes without being looked at.

## Docs & ADRs to update

docs/design/widgets.md; CHANGELOG under Fixed.
