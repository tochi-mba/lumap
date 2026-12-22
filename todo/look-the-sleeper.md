---
id: look-the-sleeper
title: The Sleeper: the whole wall is asleep, and now and then one huge eye opens
status: open
priority: 3
area: library
files: [crates/lumap-core/src/project/source_types.rs]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-22
---
Pitch: The whole wall is the side of something huge and asleep: it breathes slowly, and now and
then one enormous eye opens between the door and the shelf, looks at you, and closes.

The moment: Nothing but slow breathing for twenty minutes, then an eye half a metre wide, with
lids made of your own wall. A minute later you see that it is looking at you, and that everyone
else in the room says the same.

How it works: A wide, low mound is shaded as if it stood 4 cm out, lit from the lamp's side. What
you see is the rim of that shading, a soft band moving 10 to 20 pixels with each breath, five
breaths a minute. The lids are the scan photo of that exact patch of wall, stretched into three
folds, so the skin has your wall's marks on it. The eye is maths: streaked iris, a pupil that
widens in quiet and narrows when it is loud, a catch-light on the lamp's side. A picture that
looks straight out seems to look at every viewer, so no tracking is needed; the camera only adds a
small glance toward whoever moved. It wakes one to three times an hour by itself, on a sudden loud
noise in the music, or when the controller's trigger is pulled. Creatures on the ledges stand
still while it is open. With no scan photo the lids are plain warm light. With no music or people
it still wakes on its own.

Hard part: breathing that shows on an ordinary projector without lighting the whole wall. Light
only the rim of the mound, never its middle, and fade it before the frame's edge.

Walking away: a 4 to 5 cm bulge holds to about 45 degrees, and the stare works from every seat.

Waits for the creatures' groundwork, as the door look's own to-do said. It is a room effect for the Creatures & 3D tiles, not a Library look.

**UI/UX:** the tile is named "The Sleeper", in the Creatures & 3D tiles; its picture shows the lit rim and one shut eye, so it must read at 96 px. Without a scan it says "Scan the room first"; without a camera it only lacks the glance, and says so. The owner wakes it, or keeps it asleep, with a button, a phone button beside the controller's trigger, each with a spoken name. A loud noise wakes it once a minute at most.

**Safety:** the lids open over a second or more, only the rim is lit, and nothing is near white. The lids and the eye should differ by under a tenth of full light, as in crates/lumap-sources/src/generator/library/sleeping_door.rs, so that no noise can make a flash.

Done when: tests show it wakes one to three times an hour by itself, never twice in a minute on loud noises, stays shut when told to, and that no pixel can flash; it was looked at on the wall from three places.

## Docs & ADRs to update

- User documentation pages: `docs/design/creatures-and-illusions.md`, `docs/design/room-effects.md`.
- Docs sync & validation: `docs/terms.json`, `cargo xtask docs`, `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes & verification: `CHANGELOG.md`, `docs/reference/whats-new/0-17.md`, a card in `tryout/`.
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
