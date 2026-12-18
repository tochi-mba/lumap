---
id: jam
title: Jam: a designed show for any music playing, with nothing prepared
status: open
priority: 3
area: music
files: [crates/lumap-app/src/editor/panels/steps/bus.rs]
depends: [hear-anything-the-computer-plays, a-show-with-a-story]
added: 2026-12-15
---

The plan: Jam: a show for music nobody prepared.

**What.** Press *Jam*, play anything from anywhere, and a designed show runs until you stop it.
**Why the user would notice.** Friends put on their own songs. No files, no *Make the show*, no
waiting.
**How.** The live ear feeds the same rules as `a-show-with-a-story`, with a small state machine:
quiet, steady, rising, big, judged against the last minute. Changes fall only on the eight-bar
lines it predicts. A big part remembers its scene and uses it again when bars sound alike. Between
songs (silence over two seconds, or a new track name from Windows) it goes to first light and
takes the next palette. *Tap* and *This is one* correct it. When it is not sure of the beat it
uses slow fades, which are never wrong. Later, a wish: when Windows names the track and its place,
keep what was heard (numbers only, never sound) so the second time it plays, the full choreography
runs. That keeps a list of songs on the disk, so it needs its own switch.
**Files.** new `state/jam.rs`, `autoshow/plan.rs`, `soundtrack.rs`, `bus.rs`; room ambient gives
way as for a show.
**Needs.** `hear-anything-the-computer-plays`, `a-show-with-a-story`,
`every-surface-knows-its-part`.
**Risk and fallback.** It can only know a chorus after the first one. Speech and films: no steady
beat for ten seconds means calm, so a film does not become a disco.
**Done when.** Fed a made evening (two songs, speech, a third), scene changes are within one beat
of eight-bar lines, none during speech. Visible: it runs half an hour and never looks stuck or
frantic. **Size** large. **Value** 5. **Sure** 3.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/music.md` -- soundtrack, tempo/metre strip, markers, and live music edits.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
