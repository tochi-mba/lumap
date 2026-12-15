---
id: parts-of-the-day-cross-over
title: One part of the day fades into the next instead of cutting
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/ambient.rs, crates/lumap-core/src/project/ambient_ops.rs, crates/lumap-core/src/ambient.rs]
depends: []
added: 2026-12-15
---
When a part of the day ends with nothing after it, the scene now fades to black (Look::light, Editor::ambient_drawn_hour). Between two parts that both have a piece the swap is still a cut, on the hour, in a dark room.

Wanted: the piece that goes and the piece that comes cross over the fade length. with_ambient_look can be given two hours and a share; the sounds already fade by themselves.

Done when: a test steps from Dusk to Evening and finds both pieces part way in, never more light than one of them at full, and the same for a rule that hides one piece.
