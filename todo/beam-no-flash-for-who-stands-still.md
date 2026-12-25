---
id: beam-no-flash-for-who-stands-still
title: Somebody who stands still in the beam is never flashed with full light
status: blocked
priority: 1
area: vision
files: [crates/lumap-session/src/beam.rs, crates/lumap-session/src/beam_tests.rs]
depends: [beam-says-when-it-cannot-tell, beam-light-comes-back-softly]
added: 2026-12-22
---
Item 1 of the plan, and the fault it starts from, which is real: with the light off, the camera cannot see whether they are still there, so `Hold` lets full light back after 3 s, then 6, 12, 24, 30. Worked out in a script from beam.rs: a camera 0.64 s late lights them in full at about 4, 11, 25, 50 and 81 s and every 31 s after, for 1.0 s each (not 0.7: the 0.35 s of slack counts too); 0.1 s late, 0.5 s each; 1.5 s late, 1.9 s each.

BLOCKED on a decision by the lead or the owner, because the plan's cure breaks the rule as it stands: 8 % light and plain grey (a) is more than today's nothing while `Hold` holds, and grey also lights them where the show is black, which `BeamRaster` cannot do (it only multiplies); (b) does not work with today's numbers: 8 % of a wall 180 levels over black is 14 levels, a shadow must be 18 darker to be seen, and 36 to be sure (in_the_light.rs), which is 20 % light.

Suggested: after `Hold`'s wait, light rises slowly from dark and stops, and goes back, the moment a shadow shows, which is at about a fifth of full and never past it while the camera's picture is not in. No steady light on anybody, and no full flash. The rise must wait for the camera's lag at each step.

Done looks like: a drawn room in which somebody stands still for three minutes: never over 20 % after the first second at lags of 0.1, 0.64 and 1.5 s; the light is back within a few seconds of their leaving.

The rule for all of these (D1, todo/owner-decisions-2026-12-22.md): unsure counts as somebody there; no change may put more light on a person than before it, unless the text says who decided that; no place may step sharply between light and dark more than three times a second; Blackout wins. Never written first: a second agent reads it and it is built and tested before it lands. Part of somebody-is-in-the-light, whose last note has the audit this rests on.

## Docs & ADRs to update

- `docs/rig/beam-dimming.md`; then `cargo xtask docs`.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
