# phone-shows-last-night-note: the phone shows what came back from last night, and takes Noted

The page tests ran. **No Rust line here was compiled or run.** It adds one thing a phone link may do
(take the note away), so a second reader should look at who may.

## Files changed

- `crates/lumap-control/src/web/types.rs` (**another writer's file**): one field, `last_night`.
- `crates/lumap-session/src/state/control.rs` (**shared with other writers**): one match arm before
  the general `Param` arm in `run_remote_command`.
- `crates/lumap-session/src/state/control_batch7.rs`: `last_night_noted`, and the field filled in
  `populate_batch7_remote_state`.
- `crates/lumap-session/src/state/last_night_phone_tests.rs` (new)
- `crates/lumap-control/src/web/wire.rs`; `crates/lumap-control/assets/remote.html`, `remote.css`,
  `remote.js`, `remote-live.js`, `remote-home.js`; `tests/remote/home.test.mjs`
- `docs/interactive/phone-remote.md`, `docs/ambient/after-a-restart.md`, `CHANGELOG.md`

`web/roles.rs` is not touched. **Noted** goes as `POST /api/param` with the address
`/show/last_night_noted`, which the role table already gives to the full and show links alone; the
same way the big moments and `/ambient/friends` go. It is a request, not a value of the show: it is
taken up only from a phone link's request, and OSC, MIDI and MCP do not know the address.

## Tests written (name, and the exact command that runs them)

`node --test tests/remote/*.test.mjs` (ran 2026-12-22: `# tests 234`, `# pass 234`, `# fail 0`):

- `last night's note is said in the app's words above every tab, and Noted sends it back`
- `the room's link reads last night's note and has no Noted`

`cargo nextest run -p lumap-session --all-features -E 'test(/last_night_phone_tests/)'` (not run),
over the real socket:

- `a_phone_that_runs_the_show_reads_the_note_and_takes_it_away`
- `the_room_link_only_reads_it_and_a_guest_or_a_player_does_not_even_that`
- `noted_for_the_old_words_leaves_what_nobody_has_read`

`cargo nextest run -p lumap-control --all-features -E 'test(/web::wire/)'` (not run):

- `last_nights_note_goes_to_whoever_runs_the_show_or_the_room`; the two key counts are 36 now.

`cargo xtask docs` (`site/docs` is stale until then).

## To check by hand in the app

- Put last night's show back with a projector off: the phone and the app say the same. **Noted** on
  the phone takes it off both.

## To check on the real rig

- The projector comes on while the old words are on the phone: the note changes there by itself.

## Least sure of

- The Room link reads the note (it names projectors, as the line about the wall may) and cannot take
  it away. The to-do gives the button to Full and Show and keeps the note from Guest and Game; it
  does not name Room.
- The note stands above the tabs, beside the line about the wall as in the app, so it is on every
  tab, not only the first.
- **Noted** sends the whole note back. A request to `/api/param` may be 4096 bytes: with very many
  projectors the note would not fit, the phone says so, and it can be taken away in lumap.
- `.map(crate::resume_note::LastNightNote::line)` on an `Option<&LastNightNote>`.

## Left on the to-do

Nothing but the checks above.

## Second reading 2026-12-22

Read, not built. Nothing to fix. Names, types and visibility were looked up; `line` takes `&self`, so
`.map(LastNightNote::line)` on `Option<&LastNightNote>` fits.

- What the note can say: the show's name (every link is sent that already), projector names, what the
  position check found, and why it did not run. No file path, picture or person's name, unless
  somebody named the show or a projector so.
- **Room may read it**: that link already reads the line about the wall, and the note says why the
  wall is dark. Guest and Game get `""` from the server, not only from the page.
- `/show/last_night_noted` is not a parameter: `get_param` and `apply_patch` do not know it, so OSC,
  MIDI, cues, rules and MCP cannot reach it, and it is in neither undo nor the show file. Only a
  phone link's `POST /api/param` arrives at the arm in `run_remote_command`.
- For the lead: a program with a bare Full or Show link can press **Noted** too, with the words it
  read. Nothing on the wall changes and the check before Go live still finds a moved projector, but
  the owner may never see the note. D12 does not name this.

For the lane: `cargo nextest run -p lumap-session --all-features -E 'test(/last_night_phone_tests/)'`
first. Most likely to fail: the key count of 36 in `wire.rs`, the new match arm's place, the test
module's path in `control_batch7.rs`.
