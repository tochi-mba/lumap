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

## Second reading

2026-12-22, by an agent that did not write it. Read only: nothing was built or run but `rustfmt --check --edition 2021`
on the changed Rust files and `todo.py check`.

**What a save does to each kind of address** (`update_cue`, `cue_edits.rs`):

| Address in the cue | Before | After |
|---|---|---|
| one `capture` stores (surface opacity and visible; projector enabled, brightness, contrast, gamma; a film's play, loop and speed; the lamp's r, g, b and brightness) | what is on now | the same |
| `/show/moment`, `/source/<id>/moment` | kept | the same, also when the content is gone |
| `/source/<id>/color/*`, `/source/<id>/speed` of content still in the show | dropped | what is on now; the old value if it has none to read (a panel that follows its style) |
| `/show/blackout` off (`false`, `0`, "off") | dropped | dropped |
| `/show/blackout` on | dropped | **kept** |
| anything of a surface, projector or content that is gone | dropped | dropped |
| all else (`/show/master`, `/music/volume`, z, crop, corners, blend widths, `/source/<id>/restart`, `/ambient/*`, `/game/*`, a widget's file) | dropped | **kept, as written** |

- Blackout off can not come through a save: `as_bool` covers every way the show file can write it, and the runner
  parses the same strings. **But a kept Blackout ON can lift a Blackout for half a fade**: `cues.rs`
  (`go`, `blend_value`, `faded`) writes the value from the GO, off, on every frame until half way, over a B pressed
  meanwhile. The fault is in the runner and older than this change; the save used to remove it by accident. New to-do
  `cue-fade-never-lifts-a-blackout`, priority 1.
- A kept `/show/master` can raise Master at GO, and a kept `/source/<id>/restart` starts content again: the old save
  would have dropped both. Nothing is in the cue after a save that was not in it before, but for what is on now, so
  the cue does no more than it did. That is what the to-do asks for. A moment is kept exactly as before.
- Show file: no type, serde, schema or migration change; `values` is the same map. An older show opens the same.
- One undo step: one `edit_named`, nothing else writes the project; the status line is set after it.
- One rule: the button, its hint, the menu, the count and the save all go through `look_saved_into`; `cue_keeps`
  shares `stays` with it.
- Colour and speed: the to-do said "A cue with a hand-written address (one the capture does not produce) keeps it", so
  by the letter a hand-written colour should stay. Taking what is on now is still right: the file can not tell it from
  one *Remix look* wrote, keeping it would bring back a colour that is not on the wall after "save what is on now", the
  hint names it before the press and Undo takes it back. The changelog and What's new did not say so; now they do, and
  so does the to-do's "Done".
- The fold: its header is its accessible name; words come from `plain_words::address` and `value`, and an address
  without a name of its own reads as its parts ("logo z"). None is invented.
- Guide: `capture` stores no blackout, master or blend width: both corrected lines are true. Corrected too: a cue also
  stores whether each projector is on; the glossary (`terms.json`) said "the master", and the head of `cues.rs` said
  "blackout".
- Tests: the UI tests press the real button, menu item and fold, and assert without a way round. Before the change
  they fail (the two addresses are gone, there is no fold). `a_plain_cue_has_no_fold` alone passes without it.
- To-dos: the four are well formed and no existing one is the same; `lumap-show-asks-before-the-wall-lights` overlaps
  `show-stop-save-and-crash` and says so and depends on it.
- `## New in 0.16.1` is exactly that, once.

**Doubts**

- `show.rs` 694 and 717: the selected card now calls `capture` three times a frame, not once. Small; look at it if a
  show with hundreds of surfaces is slow there.
- `show.rs` is 985 lines and `cue_edits.rs` 966: the next change to either has to split it.
- The site and the glossary page need `cargo xtask docs` before the gate is green.

This changes what is written into a person's show, so it is of the kind that is built and tested before it lands.

**Verdict: ready to build.** `cue-fade-never-lifts-a-blackout` should be done before 0.16.1 goes out.
