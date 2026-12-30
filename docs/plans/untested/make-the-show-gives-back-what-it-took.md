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

## Second reading 2026-12-22

Read only: nothing was compiled or run here either.

**The fault is real, by reading.** `autoshow::cue_list` puts `/surface/<yours>/opacity = 0` in every
scene unless *Keep my surfaces* is on, and on the base commit no path puts it back: `cue_stop`,
`clear_show` and `for_the_file` do not touch it, and Undo keeps cue-moved values. The existing test
`making_a_show_listens_to_the_music_first_and_is_one_undo_step` (`music_tests.rs`) should already
**fail on the base commit** at `assert_eq!(e.project, heard)` and pass with this change. Run it on
both: that is the cheapest proof of the fault.

**Who writes the show, and which levels** (live = as the wall has it, own = the person's):

| Writer | Writes | Right? |
|---|---|---|
| Save, Save As, Save in the lab (`write_show`) | own | yes |
| Autosave, on its timer and `autosave_now` during a show | own | yes; after a crash the disk already holds them |
| Earlier versions (`keep_played`, `put_back_version`, `as_saved_now`) | own | yes |
| Watchdog and *last night* resume | no levels, only the cue's id, Master and Blackout | yes: the cue runs again and darkens them, and they are remembered afresh |
| Saved spots and exported spots (window and lab) | were live, **now own** | fixed here |
| A party's room, made from the open show | live | harmless: the party's own cues set them |
| Send a show | there is no such writer in this tree | |

**Fixed here**

1. `show_busy` did not count the two-second rise, so with nothing else moving the editor stopped
   drawing and the surfaces would have jumped to full at the next frame. It does now.
2. Undo of *Make the show* while a scene still faded: the cue was gone, its fade was taken for one
   of the person's own, and their levels were forgotten, so the surfaces stayed dark for good.
3. A surface deleted during the show and brought back by Undo after Stop came back dark. It waits
   in Undo's `aside` list with its own level.
4. The proof sheet (`lab/proof.rs`) stops each cue before its photo, so it would have photographed
   the person's surfaces, not the cue. It uses `cue_stop_for_a_photo`, and `cue_stop` at the end.
5. Saved and exported spots, as above.
6. Formatting of `other_name`. Three new tests, and lines in two others.

**Read and found right**

- Make the show twice: a second make waits for the first to end or be stopped, and `finish_show`
  gives back before it copies the project, so the dark is never remembered as the person's own.
- Blackout is applied to the whole picture after opacity, so nothing here lights a wall under it.
- Pause, waiting for GO, a scrub and a list that loops never count as over. A playlist's next show
  is a new `Editor`, so nothing is carried into it.
- A room falls asleep after minutes, and the rise lasts two seconds from the show's end.
- Lines touched in `music.rs`: the doc and one line of `cue_stop`; the `look` loop in
  `put_cues_at`; two lines in `apply_fade`; the last lines of `tick_cues`; two lines at the top of
  `finish_show`.

**Not decided by reading**

- Stop is a jump, not a rise: the surfaces are at full in one frame, under the made look that
  stays. For the owner: should Stop also take two seconds?
- *Stop all* is greyed out when a made scene holds without following on. The surfaces then stay
  dark until GO, or *Remove made show*. The file is right all the same.
- A value counts as the person's when it differs from what the show left. So a hand that sets
  exactly 0 while the show has it at 0 is not seen, and a rule that *holds* a surface's opacity
  over a scene change has its value taken for the person's.
- Undo of the making in mid-fade, when the person also has a list of their own that runs itself:
  the place moves to their cue, which takes the levels as its own.
- A crash during a hit resumes at the hit, which does not darken the person's surfaces: they are
  lit until the next scene. That was so before this change.
- The hover of *Stop all* (`bus.rs`) and the glossary still say only that the look stays.
- `cargo xtask docs` is still to run: the site gate fails until then.

**For the lane, first**

1. `cargo check -p lumap-session -p lumap-app --all-features --tests`
2. `cargo nextest run -p lumap-session --all-features -E 'test(/show_gives_back/) | test(making_a_show_listens)'`
3. `cargo nextest run -p lumap-session --all-features -E 'test(/music|new_show|party|undo|rule_tries|cue|versions|consent|beat/)'`
4. `cargo nextest run -p lumap-app --all-features -E 'test(/proof|music_tests|perform|mapping/)'`

No existing test was found that expects the wall to stay dark after a made show.

**Most likely not to compile**: the borrows in `give_back_when_over`; the closures over
`taken.held` and `project` in `give_back_surfaces`; the `flat_map` in `put_cues_at`.
**Most likely to fail when run**: tests that call `run` twice, as the clock goes back to 100.

## The last reading 2026-12-22

Read only: nothing was compiled or run. Read: commit d5bd8c58, and `show_gives_back.rs`,
`undo_live.rs`, the touched functions of `music.rs`, the cue runner, the show clock and the proof run.
Changed: `tick_cues` had grown to 102 lines, over clippy's 100, so it has the usual `allow`.

Faults found and not fixed, the worst first:

1. Undo after the show can bring a dark value back for good. The person sets a surface to 0.4 while
   the show holds it at 0; the show stops or ends and 0.4 stays; Undo puts back the 0 the show had
   set, `taken` is empty by then, and Save writes it. `set_param` records what the value was at that
   moment (`editor_ops.rs`), not the person's own.
2. A surface deleted during the show, then Stop, then any new edit, then Undo twice: it comes back
   dark. The new edit clears what waits aside (`bring_back_aside`, `undo_live.rs`).
3. The rise can jump. It follows the show clock, which counts a stall of up to 2 s in full: a stall of
   one second jumps half the way, one of two seconds all of it. Only a longer stall is left out.
4. Stop is a jump to full, also in the middle of the rise. The lead has decided on a 2 s rise (on the
   to-do); it is not written.
5. Blackout wins on the wall, but the rise goes on behind it: when Blackout ends, the surfaces are at
   full at once.

Found right: a second Stop does nothing. The levels live in the editor only, never in the show's file,
and are forgotten when given back or when a cue of the person's own takes the value.
