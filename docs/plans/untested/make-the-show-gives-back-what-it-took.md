# make-the-show-gives-back-what-it-took: a made show gives your own surfaces back

**Nothing here was compiled or run.** This is in the class that must be built, tested and read by a
second agent before it lands. The builds never got as far as `lumap-session`, so there are no
test summary lines, and the fault itself was read from the code, not yet seen in a failing test.

## Files changed

- `crates/lumap-session/src/state/show_gives_back.rs` (new): what a made show took, and giving it back
- `crates/lumap-session/src/state/show_gives_back_tests.rs` (new)
- `crates/lumap-session/src/state/music.rs`: cues apply their values through it; stop, end, remove, make again
- `crates/lumap-session/src/state/consent_keep.rs`: `for_the_file`, so Save, autosave and versions
- `crates/lumap-session/src/state/reconcile.rs`, `undo_live.rs`: a renamed surface is followed
- `crates/lumap-session/src/state/rule_tries.rs`: a try put back while a show was on
- `crates/lumap-session/src/state/mod.rs`: the field
- `docs/perform/show-maker.md`, `CHANGELOG.md`

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-session --all-features -E 'test(/show_gives_back/)'`

To prove the fault first, run them with the body of `give_back_surfaces` and `give_back_in_file`
emptied: those marked * should fail.

- * `removing_the_made_show_leaves_your_surfaces_as_bright_as_they_were`
- * `stopping_the_show_gives_your_surfaces_back_and_go_takes_them_again`
- * `a_show_that_plays_to_its_end_gives_your_surfaces_back`
- * `a_show_saved_while_it_plays_keeps_your_surfaces_in_its_file` (reads the file from disk)
- * `a_level_you_set_while_the_show_plays_is_yours_and_stays`
- * `undo_after_the_show_stopped_does_not_bring_the_dark_back`
- * `after_the_dark_end_your_surfaces_come_up_and_do_not_jump`
- * `a_surface_renamed_while_the_show_plays_still_gets_its_level_back`
- * `a_scrub_back_and_a_stop_give_them_back_too`
- * `a_try_put_back_after_it_stopped_the_show_leaves_them_as_they_were`
- `keep_my_surfaces_never_touches_them`, `a_paused_show_gives_nothing_back`,
  `a_look_of_your_own_that_is_dark_stays_dark`: guards against giving back too much; they pass
  without the change too

Then the neighbours: `cargo nextest run -p lumap-session --all-features -E 'test(/music|new_show|party|undo|rule_tries|cue|versions|consent/)'`,
and the `lumap-app` tests that stop a made show.

## To check by hand in the app

- Make a show without songs, GO, wait for your own surfaces to go dark, press Stop all: they are back.
- The same, but Save while they are dark, close, open again: they are not dark.
- Let a 30 second show end: they come up over two seconds.

## To check on the real rig

- Whether two seconds after the dark end is comfortable in a dark room, or people want it to stay dark.

## Least sure of

- That it compiles: `give_back_when_over` borrows `taken.held`, `taken.coming` and `project` at once.
- Stop gives surfaces back at once, under the made looks that stay where they were stopped.
- `made_show_is_over`: it relies on `next_stop`, `show_is_on` and the jukebox being quiet.
- Existing tests may expect the wall to stay dark after a made show stops or ends.
- A party's show is left as it was: it gives nothing back.

## Left on the to-do

- *Keep my surfaces* beside **Make the show**, always visible.
- A surface moved after the show was made marks it out of date.
- The hour limit said or lifted; the song list held while lumap listens.
- `cargo xtask docs`: the site pages made from `docs/` need regenerating.
