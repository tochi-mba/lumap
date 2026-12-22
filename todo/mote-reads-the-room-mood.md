---
id: mote-reads-the-room-mood
title: Mote's mood and pose come from the room's mood
status: open
priority: 3
area: companion
files: [crates/lumap-core/src/companion/mood.rs]
depends: []
added: 2026-12-20
---
Left from companion-somebody-is-in-there: MoodState::suggested_pet_mood and suggested_pet_pose have no caller, so Mote is only set by hand. Drive Mote from them. Done when a test with a simulated evening sees Mote's pose and mood change, and docs/developers/companion.md says so again.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done; read from the code, not run)

Where it lives. `MoodState::suggested_pet_mood` and `suggested_pet_pose` are in
`crates/lumap-core/src/companion/mood.rs` and grep finds no caller. Mote's own `pose` and
`mood` are fields of `PetConfig` in `crates/lumap-core/src/pet.rs`, set by hand in the pet's
panel today (`crates/lumap-app/src/editor/panels/steps/pet_illusion_ui.rs`) or by a rule. The companion's running state is in
`crates/lumap-session/src/state/companion_runtime.rs` and `companion_runtime_life.rs`; that is
where the room's mood is known each tick. `companion-somebody-is-in-there`, which this is left
from, is no longer on the list.

UI/UX.
- A person notices that Mote sits up when people come in and curls up when the room is quiet,
  without touching anything.
- It must not fight the person: add one switch in the pet's panel, "Mote follows the room's
  mood", on for a new pet. A pose or mood chosen by hand wins until the person turns the
  switch on again; the panel says which is in force ("Following the room" or "Set by you").
- A show saved before this opens with the pose and mood it had, and the switch off, so
  nothing moves that did not move before.
- A cue, a rule or OSC that sets Mote's pose still wins while it holds.
- During a show Mote follows the show's cues, not the room.
- The switch has a spoken name and is reached with Tab.
- Words to update: `docs/developers/companion.md` (as the to-do says),
  `docs/design/creatures-and-illusions.md`, `CHANGELOG.md`.

No cost: two values are set a few times a minute.

Done looks like: the test the to-do names (a simulated evening through the editor, not a
hand-built `MoodState`, sees Mote's pose and mood change); a test that a pose set by hand is
left alone; a UI test flips the switch; an old file opens with it off.

## Docs & ADRs to update

- The page that describes it under docs/, docs/terms.json for new names, CHANGELOG.md.

Note (2026-12-22, crew4-mote-reads-the-room-mood): Written 2026-12-22, not built or run: see docs/plans/untested/mote-reads-the-room-mood.md

Note (2026-12-22, crew4-mote-reads-the-room-mood): Left: save the switch in the show (an optional field of PetConfig, so the show file's format: a built change), on for a new pet, with the test that an old file opens with it off; and say 'Set by a rule' when a rule or OSC set the pose. False in the review: a new pet cannot have it on before it is saved.
