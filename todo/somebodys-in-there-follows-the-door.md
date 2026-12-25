---
id: somebodys-in-there-follows-the-door
title: Somebody's in there: the light follows its door
status: open
priority: 2
area: library
files: [crates/lumap-core/src/behind_door.rs]
depends: []
added: 2026-12-21
---
Left from look-somebodys-in-there (2026-12-21). The light's surface is grown from the door once. Regrow it when the door's corners move, remove it when the door is deleted, and take it away when the look is taken off from the light's own tile (today that blacks it and leaves it in place). Through the command bus a refused door answers 'Look was not applied.' instead of the plain reason: command_bus.rs is at the line limit.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## What is wanted

The look *Somebody's in there* puts light round a real door as if a room behind it were lit. Its light is a second surface grown from the door's corners when the look is applied (`crates/lumap-core/src/behind_door.rs`: `behind_id`, `door_of`, `reach`, `grown`, `place_with`, `refusal`). It is grown once and then forgotten, so three things go wrong: move the door's corners and the light stays where the door was; delete the door and the light stays; take the look off from the light's own tile and it only goes black and stays in the show. Also, through the command bus a refused door answers "Look was not applied." (`crates/lumap-session/src/state/command_bus.rs`, about line 691) where the editor gives the plain reason from `refusal`. `command_bus.rs` is 992 lines, at the limit: the fix goes in a module beside it. Design notes: `docs/design/somebodys-in-there.md`.

## Done looks like

- Moving a corner of the door regrows the light in the same undo step as the move. Tested through the editor's corner drag (a UI test in `ui_tests/handle_drag_tests.rs` or beside it), reading the light's corners afterwards.
- Deleting the door removes its light, its cues' and maps' mentions of it (the usual forget path), in one undo step; Undo brings both back.
- Taking the look off, from the door's tile or the light's, removes the light surface, not only its content.
- The bus answers with the reason: a test sends the look to a door that is refused (one whose projector reaches no side of it: `sides::NOWHERE`) through the bus and reads the same sentence the editor shows.
- An old show with a light grown once still opens; the light is re-tied to its door by `door_of`.

## UI/UX

- No new control. A person sees the light stay with its door while they fit the door, which today it does not.
- The light is not a thing to edit by itself: in the surface list it sits under its door ("Door > light behind") and its handles are not offered; selecting it selects the door. Say so in its hover: "This follows the door. Move the door to move it."
- Refusals say what to do: the words are `sides::NOWHERE` and `sides::NO_SIZE` in `crates/lumap-core/src/behind_door_sides.rs`, returned by `refusal`. Keep that one wording, in that one place, and make sure each ends with a next step.
- During a live show nothing is regrown unless a corner is moved live, and then without a flash. Blackout works.
- The assistant, the lab and OSC get the same reason as the person (that is the bus fix).
- Guide: `docs/design/somebodys-in-there.md`. CHANGELOG under Fixed.

## Docs & ADRs to update

docs/design/somebodys-in-there.md.
