---
id: look-unzipped
title: New look: Unzipped, a zip runs along a real edge and light pours out
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/trace.rs, crates/lumap-session/src/room/light_fx.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

One zip, two sizes: a door first, then the longest real edge of the room.

Pitch: A zip runs down the middle of the door, the two sides curl back, and there is daylight
inside.

The moment: It gets stuck halfway. It jiggles, backs up a little, tries again, and goes.

How it works: The door is lit as plain cloth, with large teeth down the middle. The pull slides
down, and behind it the sides peel apart in a smooth V with a shaded rolled edge. Inside is a
bright even sky, or the look on the surface underneath when *Inside* is set to clear. Then it zips
itself up. On a wide shape the zip runs sideways. With music each beat pulls it one notch; with
none it takes eight seconds, a pause, and eight back.

Settings: inside (sky, gold, clear; default sky, the dial); speed (0.3 to 2, default 1); cloth
tint (default denim blue); Move with the music (off).

Built from: the clear parts, the relief part for the rolled edge, the beat count.

Hard part: the opening is a depth trick if it looks like a room. Keep it one flat bright field so
it holds from every seat. Teeth must be 4 % of the short side or they blur into a line.

Done when: a test shows the teeth are joined below the pull and parted above it; renders at four
points, one of them stuck.

Cost: light to medium. Cloth and teeth are baked; only the opening's edge is shaded.

Size: medium. Wow: 5.

Also asked for as "The wall unzips" (room fx), to fold in:

Pitch: A zip pull as big as your hand runs up the longest real edge in the room, the teeth part
behind it, and light from the other side pours out.

The moment: It turns the real corner of the door frame without stopping. Then something inside
pulls it shut.

How it works: The path is the best long joined edge. Pairs of teeth sit on it; behind the pull
they part up to 40 px, with a bright rim on each flap. Inside is warm light with dust in it, a
night sky, or a pair of eyes that look out and duck. Holding a trigger pulls it, with a tick in
the hand at every few teeth. Otherwise it opens a little on a bar, or about once a minute. The gap
is narrow and what is inside is flat light, so it holds up from every seat. It does not need
people. No scan: it runs up the edge of the largest mapped surface.

Hard part: Teeth are fine detail. Space them 15 projector px apart and 9 wide, and double both
where `blur_px` says the projector is soft. Fit a smooth curve to the path, or the teeth wobble
with the pixels.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-unzipped.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
