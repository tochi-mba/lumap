---
id: show-lyric-and-word-hit-markers
title: Tap-to-mark moments and lyric/word-hit triggers on the song timeline
status: open
priority: 2
area: music
files: [crates/lumap-core/src/cues.rs, crates/lumap-core/src/timeline.rs, crates/lumap-app/src/editor/panels/steps/beat_strip.rs, crates/lumap-app/src/editor/panels/steps/show.rs]
depends: [show-simple-storyboard-and-song-timeline]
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
   - While listening to the soundtrack in edit mode, pressing **`M`** (or clicking **Mark here** on the strip) drops a glowing named flag right at the exact playback second (`At 0:47`), optionally prompting for a 1-word label (`"XTC!"`, `"Viper drop"`, `"Whisper"`).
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

Done: Users can press `M` while listening or import `.lrc`/`.srt`/JSON markers onto the song timeline, attach 1-click visual pops/word hits/cuts, and see them fire right on the syllable in Practice Wall and live playback.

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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
