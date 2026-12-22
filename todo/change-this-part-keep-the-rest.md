---
id: change-this-part-keep-the-rest
title: Try another, calmer, bigger or keep, on one part of the show at a time
status: open
priority: 2
area: music
files: [crates/lumap-core/src/autoshow/rebuild.rs, crates/lumap-app/src/editor/panels/steps/music_menus.rs, crates/lumap-session/src/state/rebuild_song.rs, crates/lumap-app/src/editor/panels/steps/beat_strip.rs]
depends: [a-show-with-a-story]
added: 2026-12-15
---
The plan: Change this part, keep the rest.

**What.** Select one part of the strip: *Try another*, *Calmer*, *Bigger*, *Colours*, *Keep*.
**Why the user would notice.** They fix the one thing they dislike and lose nothing they like.
**How.** Each works on that part's entry in the `Plan` and rebuilds only its cues through the
`cue-edits-keep-the-rest-in-time` timeline and the stretch-replacing code in `rebuild_song`. A
part the owner edited by hand (a stored or updated cue inside it) is **kept** by itself: *Make the
show again* asks nothing and leaves it, and the strip shows a small lock. Repeated parts change
together by default ("Both big parts changed"), with *Only here* to split one off. Playing on
while a part is rebuilt is allowed when the playhead is not in it.
**Files.** `autoshow/rebuild.rs` (from song to part), `autoshow/plan.rs`, `music_menus.rs`, the
strip.
**Needs.** `cue-edits-keep-the-rest-in-time`, `a-show-with-a-story`, `the-song-strip`.
**Risk and fallback.** The song's bars changed under a kept part: keep it at its time and say
"Kept, but the bars moved".
**Done when.** Test: after *Try another* on part 4, every cue outside it is the same byte for
byte. Visible: hear the part again at once with the new look. **Size** medium. **Value** 5.
**Sure** 4.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.

Note (2026-12-15, show-time): Seen while doing cue-edits-keep-the-rest-in-time: a cue of your own stored in the middle of a made show moves to the very end of the list when the show is made again (build_keeping in autoshow/mod.rs puts the new cues before all that were kept), where it plays after the end. Until parts are kept, put such a cue back at the second it started at: start_times in cues.rs and the code in state/cue_edits.rs do that for one cue already.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `rebuild_song` is in
`crates/lumap-session/src/state/rebuild_song.rs` (the front matter also names
`crates/lumap-core/src/autoshow/rebuild.rs`); `build_keeping` is in
`crates/lumap-core/src/autoshow/mod.rs` (about line 728); `start_times` is in
`crates/lumap-core/src/cues.rs`; one cue put back at its second is in
`crates/lumap-session/src/state/cue_edits.rs`; the menus are
`crates/lumap-app/src/editor/panels/steps/music_menus.rs`; the strip with the song's parts
as named blocks is `panels/steps/beat_strip.rs` and `beat_strip/parts.rs`.
`cue-edits-keep-the-rest-in-time` and `the-song-strip` are no longer on the list (done or
renamed). `Plan` comes from `a-show-with-a-story`.

Done looks like, added: the byte-for-byte test goes through the menu a person uses (a UI
test in `ui_tests/song_strip_tests.rs`: select part 4 by its name, press *Try another*,
compare every cue outside it). More tests: a hand-edited cue inside a part survives *Make
the show again* at its second (the fault in the note below); *Only here* splits one repeat
off; each action is one undo.

UI/UX:
- Where: Perform, the song strip. Click a part's block to select it (Tab and arrow keys
  reach it; its name is read, "Part 4, big, bars 33 to 48"). A small row appears under the
  strip: *Try another*, *Calmer*, *Bigger*, *Colours*, *Keep*. The same five are in the
  part's right-click menu.
- Plain words: *Keep* shows a lock with the word "Kept" beside it (not the icon alone).
  Pressing it again reads *Let lumap change this part again*.
- After a change the line under the strip says what happened and offers the way back:
  "Both big parts changed. *Only here* / *Undo*".
- A part that holds the person's own cue is kept by itself and says why: "Kept: you
  changed a cue here."
- "Kept, but the bars moved" needs a next step: "*Show me* (plays from 2 s before it)".
- Playing: the changed part can be heard at once with *Play this part*; if the playhead is
  inside the part, the change waits until it has left and the row says "Changes when this
  part ends".
- In a live show: the row is not offered (the card is locked live, as `beat_strip.rs`
  already says for the rest).
- An expert can type a seed for *Try another* in the hover menu.
- Docs: `docs/perform/show-maker.md`; CHANGELOG.

Size: medium, one change after `a-show-with-a-story`. The fault in the note (a kept cue
moved to the end) is small and wanted now: it may be taken first as its own change, and
then say so here.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/show-maker.md` -- automatic show planning, song structure, and transitions.
  - `docs/perform/music.md` -- soundtrack, tempo/metre strip, markers, and live music edits.
  - `docs/perform/cues.md` -- Perform Storyboard / Cue list workflow and transitions.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-change-this-part-keep-the-rest.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C4: this to-do owns what happens to hand-edited cues when the show is made again (kept, nothing asked, said in one line); make-the-show-gives-back-what-it-took cites it.
