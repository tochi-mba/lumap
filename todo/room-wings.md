---
id: room-wings
title: New room effect: Wings for whoever stands here
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/shadowplay.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---
Pitch: A huge pair of wings waits half folded on the wall with a gap in the middle; stand in the
gap and they are yours.

The moment: They open when you stand still.

How it works: Only the wings are lit, either side of a dark gap as wide as a person. Your own
shadow fills the gap the instant you step in, with no camera at all. With a camera, once a shadow
has stood still for a second the wings move to its shoulders, found where the shadow suddenly
widens, and unfold over two seconds. The delay reads as the wings waking up. One to four places
side by side, each with something else: wings, antlers, a crown, octopus arms. Feathers stir with
the music. Needs no scan to work fixed, and a scan to fit people.

Settings: What (wings, antlers, crown, octopus, a mix); places (1 to 4, default 1); height (child
to tall adult); colour.

Built from: the mask and following in `crates/lumap-vision/src/shadowplay.rs`, the pool; a fixed
version needs neither.

Hard part: Glare in the face. The gap stays dark from the head down, which makes this the kindest
effect to stand in. Without a camera the height is a guess, so the wings hang from a line the user
drags once.

Done when: Nothing is ever lit inside the gap, and the wings' roots sit within 6 px of the
shoulders of a test silhouette (tests).

Size: small. Wow: 4.
