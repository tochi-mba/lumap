---
id: beam-patch-as-wide-as-the-camera-is-late
title: The dark patch is as wide as somebody can walk while the camera is late
status: open
priority: 1
area: vision
files: [crates/lumap-session/src/beam.rs, crates/lumap-session/src/beam_tests.rs]
depends: [beam-says-when-it-cannot-tell]
added: 2026-12-22
---
Item 2. The edge is three raster places always (beam.rs `GROW`), 4.7 cm on a picture 2.5 m wide.

Width = 5 cm + speed x (lag + one picture + 50 ms) x D/(D-z), D/(D-z) 1.5 when not known. There is a `Track` with a speed (vision_clock.rs:286) but the app feeds it from nothing, so speed is not known today: use walking pace, 1.4 m/s, for everybody until it is (unsure counts as the worse case), and not the plan's 0.3. Centimetres need the picture's width on the wall; with no size known, take 2.5 m. Past 35 cm a shaped patch makes no sense: that is beam-three-ways-by-delay. Never narrower than today's three places.

Done looks like: a drawn person walking at 1.4 m/s past a camera 0.1 s late has no more than 2 % of head places x time over 10 % light, counted after the first picture that could show them; fails with `GROW`.

The rule for all of these (D1, todo/owner-decisions-2026-12-22.md): unsure counts as somebody there; no change may put more light on a person than before it, unless the text says who decided that; no place may step sharply between light and dark more than three times a second; Blackout wins. Never written first: a second agent reads it and it is built and tested before it lands. Part of somebody-is-in-the-light, whose last note has the audit this rests on.

## Docs & ADRs to update

- `docs/rig/beam-dimming.md`; then `cargo xtask docs`.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
