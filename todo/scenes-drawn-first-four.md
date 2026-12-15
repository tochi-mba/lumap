---
id: scenes-drawn-first-four
title: The four Scenes looks whose pictures nobody can trace are drawn by lumap instead
status: open
priority: 1
area: media
files: [crates/lumap-sources/src/generator/scenes.rs, crates/lumap-core/src/project/source_types.rs, README.md]
depends: []
added: 2026-12-15
---
Eighteen Scenes looks show a JPEG from `assets/scenes/`. Scripts from 2026-12-09 show that fourteen were copied from an AI tool's folder; nobody can say where these four come from: astrolabe_vault (Astrolabe vault), kyoto_window (Kyoto rain window), cathedral_corridor (Cathedral corridor), kintsugi_moon (Kintsugi moon). The owner left the choice to us (2026-12-15): lumap ships no picture unless we know its origin and may ship it, and these are drawn by lumap instead.

How: draw each scene in code, as the other generators are, so that it moves, fills any size of surface and asks for no picture. It need not copy the old picture: keep the idea its name promises (a window with rain, a moon with gold in its cracks) and make it stronger. Judge it from stills at three times, on a tall surface and a wide one, and beside the old one: it ships only if it is at least as good to look at. Dark edges stay black, so no rectangle shows on the wall.

Never lose a show: the look names, the generator names in the project file and their parameters stay, so a show that names one opens and plays. A test opens a literal old file for each.

Also here: take "photorealistic scenes" out of README.md, and add a test that fails when a picture is added under `assets/scenes/` without a line in a `SOURCES.md` there saying where it came from and why we may ship it. List the fourteen that stay for now in it, honestly.

Done when: the four JPEGs are gone, the four looks are drawn, old shows open, and the previews are retaken.
