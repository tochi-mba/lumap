# rooms-each-room-keeps-its-own: each room keeps its own ambient scene, in a file of its own

**Never compiled, no test run, not reviewed.** This moves and writes a person's files, so it is in the class
that is never written-first: do not merge it until it is built, its tests pass and a second agent
has reviewed it. Every build tried on 2026-12-22 ended before lumap-session was compiled (lock
queue, then the compiler killed for memory), and the last run was stopped from outside.

## Files changed

- `crates/lumap-session/src/state/rooms.rs` (new), `rooms_tests.rs` (new), `ambient_room.rs`,
  `control.rs` (`adopt_services`), `session.rs` (saving names the room), `mod.rs`
- `crates/lumap-core/src/project/mod.rs` (`Project::room`, optional, no schema bump)
- `crates/lumap-app/src/editor/mod.rs` (`with_room_file`, `Pending::NewRoom`), `frame_actions.rs`,
  `lab/rig.rs`, `panels/room_ask.rs` (new), `panels/{dialogs,mod,shell}.rs`, `ui_tests/rooms_tests.rs` (new)
- `docs/ambient/room-switch.md`, `docs/ambient/presence.md`, `docs/get-started/files.md`,
  `docs/interactive/companion.md`, `CHANGELOG.md`. The generated `site/docs` pages need
  `cargo xtask docs`; it was not run.

## Tests written (name, and the exact command that runs them)

- `cargo nextest run -p lumap-session --all-features -E 'test(/state::rooms_tests|state::ambient_room/)'`
  - `the_bedroom_is_byte_for_byte_what_it_was_after_an_evening_in_the_living_room` (the owner's question)
  - `the_single_room_file_of_an_older_lumap_becomes_the_first_room_and_is_kept`
  - `an_old_file_that_cannot_be_moved_stays_the_room_and_is_tried_again`
  - `a_show_that_takes_the_rooms_scene_in_is_marked_unsaved_and_says_so`
  - `a_show_from_another_room_takes_nothing_of_the_room_that_was_open`
  - `a_show_file_cannot_name_a_folder_outside_the_rooms`
  - `a_new_room_needs_a_name_of_its_own_and_waits_for_the_show_to_stop`
  - `a_new_show_in_the_same_room_keeps_the_room_and_its_projector` (was `a_new_show_keeps_the_room_and_its_projector`,
    which pinned the scene following into any show; it now also checks a show of another room gets nothing)
- `cargo nextest run -p lumap-app --all-features -E 'test(/rooms_tests/)'`
  - `this_is_a_new_room_starts_empty_and_leaves_the_first_rooms_file_alone`
  - `a_new_room_asks_about_an_unsaved_show_first`
- Neighbours that read or write the same files or the status line:
  `cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/room|cast|private_here|session::|consent|ambient|recover|autosave|open|new_show|settle/)'`,
  the lab's and the opening tests of lumap-app, and clippy on both crates.

Summary lines of tests really run: none.

## To check by hand in the app

- With an `ambient-room.toml` from an older lumap (keep a copy first): start, see the scene, find it
  in `rooms/my-room/` and the old file as `ambient-room.before-rooms.toml`.
- Menu > This is a new room..., a name, Enter; then Escape on a second try. The Menu shows the room.
- Open a show of the first room again; the status line says which room.

## To check on the real rig

- Carry lumap to another room, make a scene there, go back, open the first room's show.
- On Windows: the move (copy, then rename) with the settings folder open in another program.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- All of it is uncompiled. First suspects: the closure in `room_ask::sheet` borrowing `ask`, and the
  `filter(|_| !named)` borrow in `Editor::name_the_room`.
- `say_as_well` now adds to what opening said instead of replacing it. Tests that compare the whole
  status line expect `ready` before it; any other opening message breaks them.
- Escape while the name field has focus: assumed to reach `Modal::should_close`.
- `lab/rig.rs::open` no longer applies the open show's scene itself; `Pending::Open` is assumed to do it.
- If `begin_new_room` fails (disk full), the app is in an empty show of the old room, not back in the
  show that was open.

## Left on the to-do

See `todo/rooms-each-room-keeps-its-own.md`: ask before a scene goes into a show, the room's name on
screen and renaming, a damaged file naming its room, the other ways to open a show, kept casts, terms.
