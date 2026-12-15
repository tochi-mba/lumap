---
id: push-to-wall-does-not-fade
title: Push to Wall (Fade) puts the changes on the wall at once: fade them, or drop the word
status: open
priority: 2
area: editor
files: [crates/lumap-session/src/state/stage.rs, docs/get-started/top-bar.md]
depends: []
added: 2026-12-15
---
Hold Wall, change something, press Push to Wall (Fade): the new picture appears at once. push_to_wall_fade in crates/lumap-session/src/state/stage.rs only writes last_push_fade_at, which nothing but a test reads. Wanted: the held picture crosses over to the new one in about a second on every projector (the oracle and the shader alike), or the button loses its (Fade). Done when a test sees the wall half way between the two pictures, and docs/get-started/top-bar.md, Hold Wall, says it fades (today it says only that the changes go on the wall).
