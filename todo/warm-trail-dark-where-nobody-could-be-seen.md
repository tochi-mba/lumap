---
id: warm-trail-dark-where-nobody-could-be-seen
title: Warm trail stays dark where the camera could not have seen somebody
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/warm_trail.rs, crates/lumap-vision/src/warm_trail_tests.rs, crates/lumap-session/src/room/shadows.rs]
depends: []
added: 2026-12-22
---
Found in the second reading of `room-slow-magic` (2026-12-22). Light where people are: built, tested and read by a second agent before it lands; it must be done before anything calls `WarmTrail`.

`Watch::people` is 0 both where nobody is and where nobody could have been seen, and the trail takes both for nobody:

- **The show goes dark while somebody stands still.** `shadow::mask` finds no shadow where the wall should be dark, so their shadow vanishes from the mask, their place is warm, and after `WAIT` it lights up on them.
- **A place outside the camera's view**: `shadow::to_projector` gives 0 there, so somebody may walk out of that part unseen, with no distance kept from it.
- **A camera that has just frozen**: `Seen::stale` says so only after 1.5 s and its delay, longer than `WAIT`, so an empty last mask lets light come up in between.

Wanted: `Watch` gets a second mask, the places that cannot be judged. They count as somebody for the distance and for `WAIT`, and warm nothing (marking them in `people` would heat them). `lumap_vision::in_the_light::judge` (branch `w4/somebody-is-in-the-light`) tells such places apart. A mask older than the camera's usual delay and one picture counts as not known everywhere.

Done looks like: a drawn person stands still while the show behind them goes black for ten seconds, and is never lit; a person walks out of a part the camera does not see, and is lit no longer than somebody who comes in from the picture's edge; a camera that freezes on an empty wall lights nothing new.

## Docs & ADRs to update

- None until a person can reach the effect.
- ADR: none expected.
