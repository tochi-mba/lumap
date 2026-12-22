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
