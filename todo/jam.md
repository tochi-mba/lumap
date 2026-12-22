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

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** crates/lumap-app/src/editor/panels/steps/bus.rs (the transport: GO, Back, Stop all), panels/steps/soundtrack.rs (the Music card, the Show maker); the show maker's rules in crates/lumap-core/src/autoshow/; the live ear in crates/lumap-sources/src/audio/live_ear.rs and crates/lumap-sources/src/now_playing/outside.rs (largely built: see todo/hear-anything-the-computer-plays.md). `state/jam.rs` does not exist; "Jam" was not found by grep in crates/.

**On the wall:** it begins at "first light" (a calm, low look on every surface), finds the beat within about eight beats, and from then on changes scene only on eight-bar lines. Quiet parts are slow fades and few surfaces; a big part lights the whole room. Between songs it falls back to first light for a breath and takes the next colours. It ends when Jam is pressed again: a two-second fade to what was on the wall before.

**UI/UX:**
- Where: Perform workspace, the Music card, one accent button **Jam**, with the line "Play any music on this computer and the room follows it. Nothing to prepare."
- Pressing it turns "React to any music this computer plays" on if it is off, and says so ("Listening to this computer's sound. The sound is never saved or sent."). Pressing it again (now **Stop the jam**) puts back what was there.
- While it runs, a line of state in words: "Waiting for music", "Finding the beat", "On the beat, 124 a minute", "Speech or a film: staying calm". Two buttons beside it, as the song strip has: **Tap** (tap the beat) and **This is one** (the bar starts here), with hints.
- Mistakes: no surfaces mapped: "Map a surface first" with the way there. No sound device or off Windows: the button is greyed and says why. A made show is running: "A show is playing. Stop it to jam."
- Jam is not written into the show: stopping leaves the saved show as it was. No undo step is needed, and none is made.
- Live show: Jam can run live; it is the show. Blackout, GO for a made cue and Esc all still work, and Blackout wins.
- Experts: an OSC address to start and stop it, named like the other transport commands (see docs/reference/osc.md), and a key if one is free (docs/reference/shortcuts.md); the phone remote's show tab gets **Jam** and **Stop the jam** for the owner and the room phone.
- The later wish (remembering songs it has heard) keeps a list of what was played on the disk: its own switch, off by default, "Remember songs so they look better next time", with **Forget all songs**.
- All of it has spoken names and works by keyboard.

**Safety:** scene changes only on eight-bar lines, so far under three flashes a second; no strobe looks in the Jam set; no full-white scene; when unsure of the beat, slow fades only.

**Frame time:** it draws the looks a made show draws, so the looks' own cost decides. The state machine runs once a beat. Measure a half-hour run on the laptop and give the count of `frame.slow` lines.

**Done looks like, besides the made-evening test above:** a UI test presses **Jam** with a `FakeSystemSound`, reads the state lines for silence and for music, presses **Stop the jam** and finds the project unchanged byte for byte; a phone test starts and stops it through the real route; docs (a new part in the music guide, docs/design/status-and-now-playing.md or the show maker's page); CHANGELOG.md.

**Split when taken:**
1. `state/jam.rs`: quiet, steady, rising, big, and changes on the predicted eight-bar lines (the made-evening test).
2. The button, the state line, Tap and This is one, start and stop that leave the show alone.
3. Between songs, speech and films.
4. The phone and OSC.
5. Later, its own task: remembering songs.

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
