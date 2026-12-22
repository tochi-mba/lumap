# The pointer's dead *Custom loop* goes

Written 2026-12-22, not built or run.

It was dead: `set_custom_loop` had no caller in any crate, so the synth's clip was always empty and
the style played a 330 Hz tone. `custom_loop_path` was read only by its own text field. No parameter
address, cue, lab route or phone page names either. The value is saved, though, in the show and in
`ambient-room.toml`, so what is stored stays.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/ambient/snapshots.rs`: the field *Custom loop file* is gone.
- `crates/lumap-core/src/spatial_grab_audio.rs`: `GyroAudioStyle::ALL` (what the list offers) is
  without it; its label is *Plain tone*, seen only in a show that has it. The stored names are kept.
- `crates/lumap-sources/src/audio/spatial_sfx.rs`: `set_custom_loop`, the clip and its cursor are
  gone; the tone that was heard stays.
- `CHANGELOG.md`, `docs/reference/whats-new/0-16.md`, the try-out sheet. Site docs not regenerated:
  run `cargo xtask docs`.

## Tests written

```text
cargo nextest run -p lumap-core --all-features -E 'test(/a_custom_loop_an_older_lumap_saved_still_opens/)'
cargo nextest run -p lumap-app --all-features -E 'test(/the_pointers_custom_loop_is_gone/)'
cargo nextest run -p lumap-sources --all-features -E 'test(/spatial_sfx/)'
```

The second opens an old show file, reads the card, edits it, saves, and opens the list. The third is
the existing tests of the synth.

## To check by hand in the app

- **Ambient**, *Gyro pointer audio*: Off and five sounds, no custom loop, no file field under them.

## To check on the real rig

- Nothing new. The five sounds are on the sheet `spatial-audio-clocks-soundboard-and-gyro`.

## Least sure of

- The UI test clicks *Wall edge detents* and the list on a long page that scrolls.
- That an open list puts all its rows in the accessibility tree, also those it has to scroll to.
- That the saved show writes its strings in double quotes, as the test expects.

## Left on the to-do

- The stored style and path, which need a change of the file format.
- The line `Custom loop file` in `docs/ordinary-names.txt` (another crew has the file):
  `cargo xtask check-site-docs` fails until it is deleted.

## Second reading

Read 2026-12-22 against the source by an agent that did not write it. Nothing was built or run except
`rustfmt --check` (clean).

**It was dead.** `set_custom_loop` has no caller in any crate, and never had one since the commit that
brought it (`66d3c842`; the full history was searched). `custom_loop_path` was read only by its own
text field. No parameter address, cue, OSC, MIDI, lab or phone page names either; the custom loops of
`room_loops.rs` and `soundboard.rs` are another feature and are untouched.

**Old files.** `GyroAudioStyle::CustomLoop` (`custom_loop`) and `custom_loop_path` are still declared
with the same serde names, and `sanitised` carries both. The show and `ambient-room.toml` read the same
`FollowerConfig`, so neither fails to open, neither is set aside as damaged, and both are written back
whole. `parts_lost` finds nothing lost, so no "newer lumap" line.

**The picker.** Its closed text comes from the stored style (*Plain tone*, which is what sounds:
330 Hz). Opening the list changes nothing, since no row is the stored one; picking another row stores
that style, and undo brings the old one back. The unused path stays in the file, as it did before.

**The compiler's view.** Every `match` on the enum still has its arm; `ALL` is used only by the list;
`PcmClip` and `CHANNELS` are still used in `spatial_sfx.rs`. The deletions there are local, and
`audio/{sink,mixer,player}.rs` and `jukebox.rs` are untouched.

**The tests can fail.** Core: without the change `ALL` holds the style and the label differs. UI: the
label, the missing file field and the missing row all fail without it. The names it asks for exist:
egui's `labelled_by` clears the combo box's own label, so it is found as *Gyro pointer audio*.

**Fixed:** nothing needed it.

**Doubts**

- `docs/ordinary-names.txt:514` (`Custom loop file`) must go in the merge that lands this, or
  `cargo xtask check-site-docs`, and so the gate, fails (`xtask/src/site_docs/names.rs`, "is on no page
  and no screen now"). Not deleted here: another crew has the file.
- `cargo xtask docs` has to be run too, for the page of 0.16.
- The to-do asked that an old file plays *Off*. This keeps the tone and says so; the rest changes the
  file format and stays on the to-do, which is therefore still open.
- No test reads an old room file. The type is the same one the core test reads; the to-do asks for one
  with the next part.

**Verdict: ready to build.** What is stored is not changed, so it is not of the never-written-first
class. Run the two new tests before it lands: they are what shows that an old show opens whole.
