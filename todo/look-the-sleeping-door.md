---
id: look-the-sleeping-door
title: New look: The sleeping door, two closed eyes and slow breathing
status: open
priority: 2
area: library
files: [crates/lumap-session/src/scan/data.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Build the door first. The whole-wall sleeper is the same animal at room size and can follow once
creatures have their groundwork.

Pitch: The door has two closed eyes and breathes slowly; play a song and it wakes up.

The moment: The music starts, one eye opens, then the other, and wherever you stand it is looking
at you.

How it works: The door is lit evenly to its edges. Two eyelids, a brow and a mouth are drawn in
shallow relief. Breathing is the shading swelling and sinking every five seconds.
`AudioPulse::bass` follows the last bar, so it opens the lids over a second or two with no memory
needed, and the beat nods the brows. When the song stops the lids sag shut. Eyes drawn looking
straight out seem to look at every viewer at once (`any-angle.md` 1.3). The shape picks the face:
tall gets two eyes at head height, wide gets eyes far apart and a wide snoring mouth, small gets
one big eye. In silence it sleeps, and half opens one eye every few minutes.

Settings: how lightly it sleeps (0 to 1, default 0.5, the dial); breathing speed (0.3 to 2,
default 1); tint (default warm wood); Move with the music (on).

Built from: the relief part, `Canvas::sq` and `cover` in `generator/canvas.rs`, `pulse.rs`,
`set_shown_aspect` for the face.

Hard part: it must be charming, not sinister. Round lids, slow lashes, no teeth, pupils that never
snap. Try three faces on the wall and keep one.

Done when: tests show lids shut in silence, open at full bass, and no step between frames; renders
at door, shelf and square shapes show the three faces.

Cost: light. The lit door and face are baked; only the lids, pupils and one shading level move.

Size: medium. Wow: 5.

Also asked for as "The Sleeper" (creatures 3d), to fold in:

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

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-the-sleeping-door.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
