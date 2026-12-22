---
id: a-pet-with-a-life-of-its-own
title: Your pet has a character: it plays, sulks, sleeps and remembers you
status: open
priority: 2
area: library
files: [crates/lumap-core/src/pet.rs]
depends: [make-your-own-pet]
added: 2026-12-21
---
After make-your-own-pet. Character by four sliders (lazy to lively, shy to bold, sweet to cheeky, quiet to noisy) that change what it does, not only how fast it walks. By itself: naps, stretches, looks at you, chases a controller's light, dances to the music, hides, knocks a widget and looks guilty. With you: stroke it by hand or from the phone, throw it a ball, feed it, call it by name. Two pets notice each other: greet, chase, sleep in a heap. It is kind: it never dies, never begs and never punishes somebody for being away. At night it sleeps and stays dark. In a show it does only what its cue says. No camera needed for any of it; with one it also sees hands and people, on this computer only. Uses the one mind, roads and cover of creatures-one-mind-roads-and-cover.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): the pet's settings and path are `PetConfig`, `PetPose`,
`PetMood` and `path_along_ledge` in `crates/lumap-core/src/pet.rs` (898 lines: new code goes
in a new file); it is drawn by `crates/lumap-sources/src/pet.rs` (811 lines); the card is
*Creatures* under *Wall Residents* in the Interactive workspace
(`crates/lumap-app/src/editor/panels/steps/residents.rs`, button *Add Mote Pet*). It builds
on `make-your-own-pet` and `creatures-one-mind-roads-and-cover`, which are on the list but
not in `depends`: do not start before both.

On a real bedroom wall: a small lit animal on the shelf's edge, most of the wall dark. It
does one thing at a time and spends most of its time resting, so it is company, not a film.

Done looks like:
- A test steps a pet through 24 hours at speed for each corner of the four sliders: it is
  always in exactly one state, never in two places, asleep and unlit between the night
  hours, and no state lasts for ever.
- A test that with "lazy" at one end and "lively" at the other the share of time spent
  resting differs by at least a factor of two (the sliders change what it does).
- A UI test through `ui_tests/residents_tests.rs` moves each slider by name and strokes the
  pet with a button.
- A test that a cue's pet pose wins over the character while a show runs.
- Being away for a week changes nothing: a test with a week's gap finds no sulk caused by
  absence.

UI/UX:
- Where: the pet's row on the *Creatures* card, a fold *Character* with four sliders, each
  with words at both ends and a name a screen reader hears ("Lazy to lively"). A line under
  them says what the pet is like now: "Lively, shy, sweet, quiet".
- Buttons, plain words: *Stroke*, *Throw a ball*, *Feed*, *Call it*. Its name is a text box
  labelled *Name*.
- On the phone remote (Room and Full links): the same four buttons, so a child can do it
  from the bed. Guests get *Stroke* only. Say in the task's change which roles in
  `roles.rs` got what.
- Mistakes: no pet on the wall yet: the buttons are greyed with the reason "Put the pet on a
  surface first" and the step that does it. No ledge: it sits along the top of the surface.
- Removing a pet asks nothing but is one undo. Its character is saved with the show.
- In a show: it does only what the cue says. Blackout hides it. Nothing of the editor is
  drawn on the wall.
- No camera: every button still works. With a camera the card says "It can also see hands
  and people. The pictures stay on this computer."
- Safety: no flashing, no full white; at night it is dark, not dim.
- Frame time: the mind is stepped once a frame and must cost under 0.5 ms; the drawing is
  the pet's own and is measured as in `creatures-one-mind-roads-and-cover`.
- Docs: `docs/design/creatures-and-illusions.md`, CHANGELOG.

Split when taken: 1. the four sliders and the states it does alone; 2. things you do with
it, on the card and the phone; 3. two pets notice each other; 4. hands and people from the
camera.

## Docs & ADRs to update

docs/design/creatures-and-illusions.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U17: the body says 'after make-your-own-pet'; added to depends.
