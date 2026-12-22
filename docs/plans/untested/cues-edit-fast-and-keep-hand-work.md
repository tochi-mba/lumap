# Saving into a cue keeps hand-written addresses (cues-edit-fast-and-keep-hand-work)

Written 2026-12-22 by reading. Not built, not run, no test run; only `rustfmt` has read the Rust.
Site docs not regenerated. Part 1 of the to-do only.

## Files changed

- `crates/lumap-session/src/state/cue_edits.rs`: `update_cue` merges. New: `look_saved_into` (what the cue would
  hold; the one rule for the button, its hint and the save), `cue_keeps` (what stays), and the status line.
- `crates/lumap-session/src/plain_words.rs`: `cue_changes` asks `look_saved_into`, so the hint cannot differ.
- `crates/lumap-app/src/editor/panels/steps/cue_keeps.rs` (new), `mod.rs`, `show.rs` (one line): the fold
  *Also sets 3 more things* on the selected cue in the cue list.
- `docs/perform/cues.md`, `docs/reference/whats-new/0-16.md`, `CHANGELOG.md`. The guide also said that cues capture
  blackout, master and blend widths; `capture` does not, so that is corrected.

The rule: an address a new cue stores takes what is on now. Any other stays with its value, except: a colour or
speed of content (what *Remix look* writes) takes what is on now; one of a surface, projector or content that is gone
goes, as before; `/show/blackout` off goes, as before, so an old cue saved again does not end a blackout.

## Tests written

- `cargo nextest run -p lumap-session --all-features -E 'test(/saving_the_look_into_a_cue_keeps/)'`
- `cargo nextest run -p lumap-app --all-features -E 'test(/cue_keeps_tests/)'`: the button, the menu, the fold, one undo.
- Touched by this: `cargo nextest run -p lumap-session --all-features -E 'test(/cue_edits|plain_words|big_moment|control_tests/)'`
  and `cargo nextest run -p lumap-app --all-features -E 'test(/control_tests|perform_menu_tests|keyboard_tests|cue_pictures|a11y_tests|every_control/)'`

## To check by hand in the app

- Write `"/show/master" = 0.6` into a cue in a show file, open it, change a surface, save into the cue: the line at
  the bottom says it was kept, and the fold lists it.
- *Remix look*, change the colour in Design, save into the cue: GO brings the colour you changed to.
- Point at the save button: only what changes is listed.

## To check on the real rig

- GO to a cue saved this way: the wall shows the saved look, and the kept values as before.

## Least sure of

- That it compiles.
- That a colour or speed should take what is on now even when a person wrote it by hand: the file cannot tell it from
  one *Remix look* wrote, and keeping the old one would make "what is on now" untrue.
- An old show whose cues hold master or blend widths (the guide said they did; no lumap in the history here stored
  them) keeps those old values when saved again. The fold shows them.
- The new fold makes the selected card one row higher for such cues; tests that click under it scroll first.

## Left on the to-do

- Build, test, second reading. The rest is split off: `cue-keys-back-stop-next-previous`, `cues-several-at-once`,
  `lumap-show-asks-before-the-wall-lights`, `cue-save-line-undo-and-remove`.
