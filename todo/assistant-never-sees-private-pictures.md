---
id: assistant-never-sees-private-pictures
title: Photos, shadows and voices people brought are blanked out of any picture an assistant is given
status: open
priority: 2
area: app
files: [crates/lumap-session/src/state/companion_view.rs]
depends: []
added: 2026-12-15
---
The AI companion and the lab can be given a picture of the wall
(crates/lumap-session/src/state/companion_view.rs). Once people bring photos, shadows, hand prints
and voices into the room, that picture can hold somebody who never agreed to it.

Do: mark content as private (everything made by Bring it to life, photo frames, the live camera
and anything caught from a person) and draw it as a plain grey shape with its name in every
picture made for an assistant, unless the owner ticked a box that lets assistants see photos. Log
that it was blanked.

Needed before the first of the Bring it to life tiles ships.

Done when: a test makes the companion's and the lab's picture of a wall with a photo on it and
finds none of the photo's pixels, and finds them when the box is ticked.
