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
  in `rooms/my-room-xxxxxx/` (six random letters and digits) and the old file as `ambient-room.before-rooms.toml`.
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

## Second reading 2026-12-22

By an agent that did not write it. Read only: nothing was compiled or run, but rustfmt and `todo.py check`.

**Faults found in the first version, and fixed here**

- **The move could end with an empty room.** A crash after the first room's folder was made and
  before the copy was in it left a folder, which the next start took for "rooms exist": the scene
  was never moved. The move now asks whether any room *holds a scene* and finishes what is half done.
- **A failed move removed the whole `rooms/my-room` folder**, which a second lumap could have just
  filled. Nothing in the rooms folder is removed any more.
- **Two lumaps shared one temporary name**, so a half-written copy could be renamed into place. The
  copy now goes through `settings::write_whole_bytes` (a name for each process, flushed, renamed).
- **`ambient-room.before-rooms.toml` could be written over** by a second rename. A free name is taken.
- **An old and a new file together** (an older lumap run afterwards) was silent. The rooms stay, the
  old file goes to `ambient-room.before-rooms-2.toml`, and the status line says so.
- **A show that names no room** wrote the room that happened to be open. With several rooms known
  it now writes none until it is saved (`RoomsHere::waits`), and says so.
- **A recovered draft, or an earlier version put back, of another room** wrote the open room's file.
  `follow_the_shows_room` (in `reconcile_after_project_change`) goes to the show's room first.
- **A new room that could not be made** left an empty show writing to the old room. The room is made
  before anything is started; on failure the open show stays and the sheet returns with the reason.
- **Escape did not close the sheet** (`handle_shortcuts` consumes it before the sheet is drawn, and
  passed it to the editor), and **Enter did nothing** (the field took the focus back before
  `lost_focus` was asked). The sheet is now an `ActiveModal`.
- `egui::Id::new` is deprecated in egui 0.37 and fails `-D warnings`: `Id::unique`.
- A list of rooms that cannot be read is not written over; a damaged one is kept as `rooms.unreadable.toml`.

**The move, and what a start finds after a crash following each step**

| Done so far | On the disk | The next start |
|---|---|---|
| nothing, or the folder `my-room-7f3k2a` | the old file | moves it, into that same folder |
| part of the copy | the old file, and a stray `.ambient-room.toml.<pid>.tmp` | moves it into the same folder; the stray stays |
| the copy renamed into place | the old file and a whole copy | finds the room by its bytes, copies what is beside it, renames the old file |
| the files beside it | the same | renames the old file |
| the old file renamed | the room, and the original as `before-rooms` | nothing left to do |

A read-only folder or a full disk leaves the old file in use, says so, and tries again at the next
start. Rooms with scenes already there are never copied over. Two lumaps started for the first time
in the same instant can each make a *My room* with a whole copy: nothing is torn or lost, but there
are then two.

**Not decided by reading**

- The folder itself is not flushed after a rename (as everywhere in lumap): after a power cut the
  order of the two renames is the file system's promise.
- If the list of rooms is lost or locked, which room was last here is lost with it: an untitled
  start is then in the first room by name.
- `lab/rig.rs`: only the seven lines in `open` that captured and applied the scene are gone;
  `Pending::Open` does both through `preserve_room_ambient_from`. Playlist, demo, spot and First light
  still do not read the room's scene (to-do point 4).

**For the lane, first**

1. `cargo check -p lumap-session --all-features --tests`, then `cargo check -p lumap-app --all-features --tests`
2. `cargo nextest run -p lumap-session --all-features -E 'test(/rooms_tests|ambient_room|settings_spend|recover|versions|party|private_here|ambient/)'`
3. `cargo nextest run -p lumap-app --all-features -E 'test(/rooms_tests|shortcut|playlist|last_night/)'`

New tests: `a_move_the_power_cut_short_is_finished_at_the_next_start`,
`a_show_that_names_no_room_writes_no_rooms_file_until_it_is_saved_here`,
`what_brings_another_rooms_show_back_goes_to_that_rooms_file`, `a_room_that_cannot_be_made_changes_nothing`,
and in lumap-app `a_room_that_cannot_be_made_starts_nothing_and_asks_again_with_the_reason`.

Most likely not to compile: the `inspect_err` closure in `Editor::make_room`; `Index::load`'s
`..Self::default()` with the two `#[serde(skip)]` fields; the borrow of `dir` in `wait_for_a_room`.

**A room's id is its own on every computer** (the lead's decision, 2026-12-22, by the second reader;
not compiled either). An id is the name's slug, a hyphen and six of a-z0-9, from
`std::hash::RandomState` (seeded by the system) over `autosave::writer_id()` (process, time, count): no
new dependency. The first room's too, so the move finds a half-done room by its folder (`my-room-` and
six) or by the bytes in it. d5389e9d made a room out of an unknown id in a show file; now such a show
has no room chosen, takes nothing in and writes no room's file, through edits and saves, until
**Menu > Put this show in ...** (`Editor::put_show_in`). Undoing past that choice takes it back, and says so.
Reserved names no longer need `room-` in front: `con-7f3k2a` is an ordinary folder.

New tests: `two_computers_never_give_two_rooms_the_same_id`,
`a_friends_show_writes_no_room_of_this_computer_until_one_is_chosen`, and in lumap-app
`a_friends_show_is_put_in_a_room_from_the_menu`. Most likely not to compile here: the `holds_it` closure
and the `begun` borrow in `bring_old_file`, and `remove_temp::<String>` in `room_ask::sheet`.
