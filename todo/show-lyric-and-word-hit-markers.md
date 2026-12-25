---
id: show-lyric-and-word-hit-markers
title: Tap-to-mark moments and lyric/word-hit triggers on the song timeline
status: open
priority: 2
area: music
files: [crates/lumap-core/src/cues.rs, crates/lumap-core/src/timeline.rs, crates/lumap-app/src/editor/panels/steps/beat_strip.rs, crates/lumap-app/src/editor/panels/steps/show.rs]
depends: [made-things-stay-safe]
added: 2026-12-18
---
Making a truly musical show (like triggering an emblem when the singer says `"XTC"`, cutting to emerald on `"The Viper"`, or dropping the mirrorball right on `"Baby"`) requires tying visual accents to exact song moments and words -- not just generic 4-bar fades. Today users have no simple way to mark lyric phrases or exact hits on a song in lumap.

Add song Lyric & Moment Markers with zero-jargon 1-click visual triggers:

1. Data model (`crates/lumap-core/src/cues.rs` and `timeline.rs`):
   - Add `SongMarker { id, time_s, label, kind: MarkerKind }` (`Drop`, `Lyric`, `VocalHit`, `Switch`, `Custom`) and optional `hit: Option<MarkerAction>` stored cleanly under `#[serde(default, skip_serializing_if = "Vec::is_empty")]` on `Project` / soundtrack metadata -- ZERO `SCHEMA_VERSION` bump!
   - Support pure-Rust parsers for importing existing timing files onto the active song:
     * Standard `.lrc` lyric files (`[01:23.45]Line text`)
     * `.srt` subtitle files
     * Simple JSON word/phrase arrays (`[{ "time": 12.4, "text": "XTC", "kind": "hit" }]`, matching Selecta/WhisperX/audacity label exports!).

2. Tap-while-listening & Timeline UI (`beat_strip.rs`, `show.rs`):
   - While listening to the soundtrack in edit mode, pressing **`K`** (or clicking **Mark here** on the strip) drops a glowing named flag right at the exact playback second (`At 0:47`), optionally prompting for a 1-word label (`"XTC!"`, `"Viper drop"`, `"Whisper"`).
   - Dragging a marker flag along `beat_strip.rs` shifts its `time_s` (snapping near detected kicks/beats unless holding `Alt`/`Shift`), pushing one undo step.
   - Add an **Import lyrics / markers...** button accepting `.lrc`, `.srt`, `.txt` (Audacity labels), or `.json` word timings.

3. 1-click **Attach Visual Pop** to any marker:
   - Clicking a marker opens a tiny popover where anyone can pick what happens at that exact instant (no programming or cue math needed):
     * **Word / graphic popup** (projects the marker's text or chosen PNG/loop boldly onto a chosen surface for e.g. `1.2 s`, auto-clears cleanly!)
     * **Flash accent / switch** (momentarily pulses an accent surface / hidden strip / brightness bump)
     * **Jump to moment** (cuts or snaps straight to a chosen Storyboard moment cleanly on that word!)
     * **Split / punch blackout** (tight 1-beat hush right before the hit).

4. Tests & invariants:
   - Unit tests for `.lrc`, `.srt`, Audacity `.txt`, and JSON marker parsing, drag snapping, backward-compatible TOML roundtrip without bumping `SCHEMA_VERSION`, and UI tests in `lumap-app`. Keep all files <= 1000 lines, functions < 100 lines, ASCII `-`/`--` only.

Done: Users can press `K` while listening or import `.lrc`/`.srt`/JSON markers onto the song timeline, attach 1-click visual pops/word hits/cuts, and see them fire right on the syllable in Practice Wall and live playback.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Checked against the code 2026-12-22

- `crates/lumap-core/src/cues.rs`, `timeline.rs`, `crates/lumap-app/src/editor/panels/steps/beat_strip.rs` and `show.rs` exist. `SongMarker` and "Mark here" are not found by grep: new. The song strip's tests are `ui_tests/song_strip_tests.rs`, `soundtrack_tests.rs`, `music_tests.rs`. The soundtrack is `crates/lumap-core/src/soundtrack.rs`; the Music card is `panels/steps/soundtrack.rs`.
- **The key M is taken.** `crates/lumap-app/src/editor/shortcuts.rs` uses plain M for mute (the ambient sound; see `ui_tests/show_tests/live_keys.rs`) and Ctrl+Shift+M for the wall simulator. Decided (D3): marking uses K, in the editor only and never in a live show (the live key table is keys-that-act-in-a-live-show). List it in `docs/reference/shortcuts.md`.
- "Storyboard" and "Practice wall" are words the app uses (`panels/show_mode.rs`, `shell_chrome.rs`); check each name on a button against the app before writing it.
- New files stay under 1000 lines; the popover and the parsers are modules of their own.

## UI/UX

- Where: Perform, the Music card's song strip. *Mark here* is a button on the strip beside the play controls, with the key shown on it. A marker is a small flag with its word; flags have accessible names ("Marker XTC at 0:47") and can be reached with Tab, moved with the arrow keys (a beat at a time; with Alt, a hundredth of a second), renamed with Enter and removed with Delete. Removal is undoable; nothing asks.
- Naming is optional: pressing the key drops "Marker 3" and playback goes on; the name field opens only if the person clicks it, so marking by ear is not interrupted.
- The popover says what will happen in plain words, with the numbers for an expert: "Show the word on: Wall, for 1.2 s". Its four choices need plainer names than the list above: *Show a word or picture*, *Flash a surface*, *Jump to a moment*, *Dark for one beat*.
- Safety: *Flash a surface* is limited to 3 flashes a second across all markers (markers closer than a third of a second do not each flash; the strip says "Too close together to flash each one"), and never full white. *Dark for one beat* is a dip, it must not fight blackout: blackout always wins and stays.
- Import: *Import lyrics or markers...* opens the file dialog. Result in words: "Added 42 markers from song.lrc." or "This file has no times lumap can read. It should look like [01:23.45] words." Importing onto a song that has markers asks: *Add to them* / *Replace them* / *Cancel*. One undo step.
- Empty state on the strip: "No markers yet. Play the song and press Mark here on the moments that matter."
- Live show: markers fire with the song's clock (the heard position, see sound-delay-that-measures-itself); marking and editing are off in show mode. Nothing of the popover is on the projector.
- Phone remote: nothing in the first change.
- Guide: `docs/perform/music.md`; `docs/reference/shortcuts.md`; `docs/reference/project-file.md` for the new optional fields; `docs/terms.json`: "marker". CHANGELOG under Added.

## Split when taken

One change cannot do this. In order: (1) markers in the project (optional fields, round-trip test), *Mark here*, drag with snapping, undo, the strip's flags; (2) import of `.lrc` and `.srt`, then Audacity labels and JSON; (3) what a marker does, one kind at a time, starting with *Jump to a moment* (it reuses cues), then *Show a word or picture*, then the flash and the dip with the safety test.

Check first whether a marker's action should be a cue that fires at a song time rather than a new `MarkerAction`: the cue list already has follow-ons and a clock (`cues.rs`), and CONTRIBUTING.md asks for the function that exists.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/music.md` -- soundtrack, tempo/metre strip, markers, and live music edits.
  - `docs/perform/cues.md` -- Perform Storyboard / Cue list workflow and transitions.
  - Expand `docs/perform/cues.md` & `docs/perform/music.md` with Storyboard & Marker sections + add dark-room screenshots under `docs/images/`.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-show-lyric-and-word-hit-markers.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D3 decided: lyric markers use K, not M (M is mute). D7 decided: 'Flash a surface' and 'Dark for one beat' are held by the one output limiter of made-things-stay-safe (three flashes a second, built-in looks and the strobe included); added to depends.
