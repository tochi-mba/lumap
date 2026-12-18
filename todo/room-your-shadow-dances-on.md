---
id: room-your-shadow-dances-on
title: New room effect: Your shadow dances on after you sit down, or beside you a bar behind
status: open
priority: 2
area: library
files: [crates/lumap-session/src/vision.rs, crates/lumap-vision/src/shadow.rs, crates/lumap-session/src/room/signals.rs, crates/lumap-vision/src/shadowplay.rs, crates/lumap-session/src/scan/multicam.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [catch-a-still-shadow]
added: 2026-12-15
---

One recorder, two uses: eight seconds of shadow played back once the person has gone, and the same
recording read one, two and three bars late while they dance.

Pitch: Dance in the beam for eight seconds, sit down, and your shadow goes on dancing.

The moment: Someone walks back to the sofa and their shadow does not.

How it works: The wall gets a warm pool of light that fades out at its edges. The camera's outline
of the real shadow is recorded, then played back as a hole in that light, with the same soft edge
a real shadow has. Others join, up to eight. Start it from the tile, or by standing still with
both arms up. The second thing you notice: once music plays, each shadow is stretched to whole
bars and the crowd falls into step. No people: the old shadows dance dimly. No music: each loops
at its own length. No scan or camera: the tile says what is missing. Kept: black and white
outlines only, in memory until tonight ends, or with the show if you press *Keep*.

Settings: Length 4 to 16 seconds (8); Shadows kept 1 to 8 (5); Warmth of the light 0 to 100 %
(60); Keep: tonight or always (tonight).

Built from: `Seen::shadows` in `crates/lumap-session/src/vision.rs`,
`crates/lumap-vision/src/shadow.rs` and `shadowplay.rs`, `known_beat` in
`crates/lumap-session/src/room/signals.rs`, `expectation` in `room/shadows.rs`.

Hard part: lumap must not take a played-back shadow for a person. The old shadows have to be part
of what the camera is told to expect. Slow cameras give jerky outlines, so blend the shape between
two of them.

Done when: a test records a moving shape and plays it back within 4 px; with five playing and
nobody there, the finder reports no shadow for a minute.

Size: medium. Wow: 5.

Also asked for as "Shadow round" (room fx), to fold in:

Pitch: Dance in the light, and you from one, two and three bars ago dance beside you in colour, in
time, like people singing a round.

The moment: Realising you can plan for it, and waving to yourself.

How it works: The last 32 seconds of shadows are kept small (160 x 90, black and white). Each echo
replays them whole bars late. The camera's delay is taken off that wait, so an echo lands on the
beat even when the camera is 1.5 s behind: one bar at 120 beats a minute is 2 s, and a song whose
bar is shorter than the delay waits two. Echoes step sideways and are coloured light, always
brighter than the pool, so they never count as new shadows. Everyone in the light gets their own.
No music: steps of 4 s. Nobody there: the last phrase goes round twice more, fading. No camera:
the tile says it needs one.

Hard part: A phone's delay drifts. Measure it again when the effect starts by dimming the pool
gently once and timing when the camera sees it, and allow a nudge by hand.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-your-shadow-dances-on.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
