---
id: five-generative-room-effects
title: Five generative room effects: living patterns that grow on the real room
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
Asked for by the owner on 2026-12-21, after the ten of ten-more-room-effects: five more, better, from research into generative art (reaction-diffusion, slime-mould agents, differential growth, flow fields) and room projection research (Microsoft's IllumiRoom, RoomAlive and Reality Distortion Room). Each is a simulation that runs ON the scanned room, so it could not exist on a blank wall. Each runs its simulation on a small grid (about 160 wide) and draws it up, is the same for the same seed and time, and never draws near the border of the projector's picture.

1. Slime Roads (slime-mould agents). Thousands of tiny agents leave glowing trails and follow each other's. The room's things and corners are food: within a minute the trails settle into a living network of roads that joins every object by the shortest ways, going round what is in the way. Move the seed and it finds other roads. Moment: it has drawn the map of your room without being told where anything is. Settings: how many, how fast it forgets, colour.

2. Turing Skin (reaction-diffusion). A pattern of spots and stripes grows over every face like an animal's coat, and each thing gets its own: the two numbers that decide spots or stripes are set from the room (stripes run along edges, spots on open wall, finer on near things, coarser on far ones), and the pattern never crosses a real edge. Moment: the shelf is a zebra and the wall behind it a leopard, and the line between them is the shelf's own edge. Settings: scale, speed, two colours.

3. Coral Edge (differential growth). A thin line starts on a real edge and grows longer than the room it has, so it folds and ruffles like coral or a lettuce leaf, filling the face it is on without ever crossing itself or an edge. Over minutes a bare wall becomes a brain-coral. Moment: it reaches the picture frame and folds round it. Settings: how fast, how tight the folds, colour; it recedes when full.

4. Wind Tunnel (flow field). Fine streaks of smoke stream across the room and part round every real thing as air does round a car in a wind tunnel: squeezed and fast past edges, slow and curling in the lee of objects, with small eddies shed behind them. The flow is worked out from the room's edges and depth, not painted. Moment: you see the wake behind your own lamp. Settings: wind direction, strength, how much smoke; with music the gusts follow the beat.

5. The Room Bends (after the Reality Distortion Room). Shading only, no pattern: lumap knows how far each place is, so it can light the room as if its shape were different. A slow swell passes through and the flat wall seems to bulge towards you and sink back; a real box seems to flatten into the wall; the far corner seems to stretch away. Moment: a wall you know is flat is breathing. Settings: which bend (swell, stretch, flatten), depth of the bend, speed. Needs depth or its ordering from the scan: on a scan with none it says so and is not offered.

## Docs & ADRs to update

docs/design/room-effects.md and docs/design/library.md.

Note (2026-12-22, lumap-todos): 2026-12-22: not started. The owner asked for five more generative room effects, better than the ten, after researching generative art; wait until ten-more-room-effects is merged so they share its kit.
