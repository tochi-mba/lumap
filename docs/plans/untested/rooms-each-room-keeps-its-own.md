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

## Third reading 2026-12-22

By a third agent, who wrote none of it. Read only: nothing was compiled or run, but rustfmt and `todo.py check`.

**The move, step by step (`bring_old_file`).** Nothing in it deletes or writes over the old file: it is
read, and at the end renamed to a name `free_name` found unused (`-2`, `-3`, and so on). What a power
cut leaves after each operation, against the table above:

| After | On the disk | The next start |
|---|---|---|
| reading; making `rooms/`; making `rooms/my-room-xxxxxx/` | the old file | uses the folder already begun, or a new one |
| writing or flushing the temporary copy | the old file, a stray `.tmp` in the room | copies again into the same room; the stray stays |
| renaming the copy to `ambient-room.toml` | the old file and a whole copy | the same bytes: finishes the files beside it, then renames |
| each file beside it | the same | copies what the room lacks, then renames |
| renaming the old file | the room, the original as `before-rooms` | nothing to move; `rooms.toml` is written again from the folders |

Two rows the table did not have:

- **The old file cannot be renamed** (Windows, another program holds it) and the room is then
  edited: the next start sees two different scenes and says "An older lumap left a room's scene".
  The words are wrong; the room and the original are both kept.
- **The worst row: a power cut just after both renames, on a file system that keeps the second and not the
  first.** The folders are not flushed. The original is whole as `before-rooms`, but the room is empty and
  nothing says so. Nothing is lost; the person has to know where to look.

A read-only folder, a full disk and an unreadable old file leave the old file in use or untouched and say
so. An old file that is not TOML is copied as it is, set aside in the room, and the last good copy is
taken; the original bytes stay as `before-rooms`. If only the files beside it cannot be copied, they
stay beside the settings and are not tried again.

**Faults found and fixed**

- **Two lumaps starting together:** one that found the old file gone between looking and reading took it for a
  failed move, and went on writing a new single file. The old file is now read once, first; gone means done.
- **"Put this show in ..." was not an undo step.** Undo took back the edit before it as well, and for a show
  that names no room, Undo left the room's file open for writing: it could write the show's scene there.
  The choice and the scene that came in with it are now one step, and undoing it makes the show wait again
  (`RoomsHere::chosen`, cleared by saving).
- **A damaged room file could be written over** when a show came to the room without reading it (playlist, First
  light, the lab: `adopt_services` only). `keep_room_ambient`, which every writer of the scene goes through,
  now sets a damaged file aside and leaves one it cannot read alone.
- Saving a show that waited puts it in the room without looking at the room's file. It now looks first, so the
  room's scene is copied to `ambient-room.last.toml`.
- A recovered draft that still waits for a room says so, not only a friend's.

**Read and found right:** ids are lower-case letters, digits and hyphens, at most 55 long; `..`, slashes, device
names, trailing dots and capitals are refused from a show and from `rooms.toml`, so none leaves the folder or
meets another on a disk that ignores case. An empty, Arabic or emoji name gives `room-xxxxxx`. Two rooms in
one millisecond differ by the count and by `RandomState`. With no room chosen `room_file` is `None`, and
the scene, the override and kept casts all start from it. `room` is optional with a default: no schema bump.
lumap 0.12 and later keep it as an unknown field; 0.10 and earlier drop it when they save, and the show
then names no room. egui 0.37: every id in the change is `Id::unique`; `remove_temp` needs only `Default`.
The `begun` and `holds_it` borrows read as sound. The "cannot be made" tests put a folder where `rooms.toml`
goes, which root cannot read or replace either.

**Tests.** The crash test lacked two real stops and had one that is not a power cut (`SceneAndList`: the failed
rename); `FilesBeside` and `Renamed` are added. New: a third old file is `-3`;
`a_damaged_old_file_is_kept_and_the_last_good_scene_comes_into_the_room`,
`a_damaged_file_of_a_room_come_to_unread_is_not_written_over`,
`undoing_the_choice_of_a_room_takes_it_back_and_writes_no_file`. No older test was found loosened. There is no
test of two lumaps at once, nor of an older lumap reading `room` (only the general unknown-field test,
`migrates_v1_to_v2_and_preserves_unknown_fields_round_trip`).

**For the lead**

- A show with a scene of its own that is put, or saved, in a room replaces that room's scene at the first edit
  there. The room's own is then only in `ambient-room.last.toml`, until the next start or opening reads
  the room again. Should lumap ask first (to-do point 1), or keep a dated copy?
- Whether the worst row above is worth flushing the folders, or a line at start when `before-rooms` is there and no
  room has a scene.

**For the lane:** the commands of the second reading stand. Most likely not to compile here: moving
`safety_sources` out of the boxed room in `keep_room_ambient`, and the `read` match in `bring_old_file`.

## The last reading 2026-12-22

Only b43971de, by somebody who did not write it. Read, not built and not run. No code was changed; the two
things the lead put off are on the to-do now.

**This stops the change from landing:** put a show in a room, save, undo once, and the room's scene is gone.
A show with a file that names no room and has no scene, two rooms known: *Put this show in My room* brings the
room's scene in, as part of the undo step. Saving clears `rooms.chosen` (`session.rs`, `write_and_adopt`).
Undo then takes the scene and the room's name out of the show, but `follow_the_shows_room` (`rooms.rs`) no longer
makes it wait, so `room_file` is still the room's, and `undo` (`reconcile.rs`), seeing another ambient scene,
calls `keep_room_ambient`: an empty scene goes over the room's `ambient-room.toml`. The person sees only
their show without the scene. Redo brings it back, and until the next start or opening `ambient-room.last.toml`
has it; then the empty room is copied over that too. A friend's show is safe: it names an unknown room and
waits again. The new test undoes only before a save, so it does not see this.

Can wait:
- Undo then Redo of an unsaved choice writes the room's file when the scene came in with it: the show's scene
  as it was at the choice, with the show's own night mode, followers and so on in it. The choice writes nothing.
- With a scene of its own in the show, an edit after the choice replaces the room's scene, and undoing both
  does not put the room's back: it is in `ambient-room.last.toml` only (the dated copies on the to-do).
- `keep_room_ambient` and `read_room_file` rename a damaged file to the one name `ambient-room.unreadable.toml`:
  a second damaged file replaces the first. A rename that fails writes nothing over the damaged file.
- When `keep_room_ambient` sets a damaged file aside, its words do not say that the last good scene is in
  `ambient-room.last.toml`, and the next start writes over that.
