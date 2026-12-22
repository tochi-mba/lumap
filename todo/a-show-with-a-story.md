---
id: a-show-with-a-story
title: The show maker plans the whole song first: one idea per part, three colours, darkness before the big moment
status: open
priority: 2
area: music
files: [crates/lumap-core/src/autoshow/mod.rs, crates/lumap-core/src/autoshow/looks.rs, crates/lumap-core/src/cues.rs]
depends: [every-surface-knows-its-part]
added: 2026-12-15
---

What is wrong: **Changes land late.** Seen. A scene's fade starts on the bar and ends after it
(`autoshow/mod.rs:244`): two beats after in middle passages, half a beat after in loud ones. A
designer lets the change finish on the bar. Fades are also straight lines, which look like a
switch at the dark end. *Fix:* part of this task.

The plan: A show with a story.

**What.** The show maker plans the whole song first and then places light.
**Why the user would notice.** They recognise the chorus. The big moment is big because the one
before it was dark.
**How.** A `Plan` between the score and the cues, kept in the project, one entry per part: scene,
colours, how many objects, how much movement, seed, locked or not. The rules, each a pure function
with a test:
1. *One idea per group.* Parts of one group share a scene; each return adds one thing (an object,
   a colour, a layer).
2. *Three colours a song*, from a small set of palettes; looks are tinted, not left in their own
   colours. The next song takes another palette.
3. *A budget.* Use at most two thirds of everything until the last or loudest big part. Something
   always stays dark except there.
4. *The hush.* Before a big part that follows a rise, dark for the last beat (a whole bar for the
   last one), then the hit on one. Never twice in eight bars.
5. *Hits only where the song hits*: on the first beat of a big part and on measured accents, at a
   level that follows their size. Not on each bar.
6. *Changes finish on the beat.* Start the fade early by its length; ease it. Cuts stay cuts.
7. *Change at parts.* In a part longer than 16 bars make one small change half way. Moods for the
   owner, three words: **Calm**, **Lively**, **Wild**: they change only the budget, the hit count
   and the movement. The same seed gives the same show; *Try another* changes the seed.
**Files.** new `autoshow/plan.rs`, `autoshow/mod.rs`, `autoshow/looks.rs` (tint, density),
`cues.rs` (an `ease` field, default straight), `soundtrack.rs`.
**Needs.** `the-parts-of-a-song`; better with `better-ears-for-songs`.
**Risk and fallback.** Taste. Ship with the old maker behind *Show maker style* for one version
and compare on the wall. With no parts known, today's groups of bars feed the same plan.
**Done when.** For a made song: same group, same scene; the last beat before the last big part is
black; at most three colours; no more than one whole-room hit in four bars outside the peak.
Visible: shown the strip without sound, a friend can point to the chorus. **Size** large.
**Value** 5. **Sure** 4.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): the maker is `crates/lumap-core/src/autoshow/mod.rs`
(`build_keeping` about line 728) and `autoshow/looks.rs`; cues and `start_times` are in
`crates/lumap-core/src/cues.rs`; the session side is
`crates/lumap-session/src/state/rebuild_song.rs`; the button *Make the show again* is in
`crates/lumap-app/src/editor/panels/steps/soundtrack.rs`. There is no `Plan` type in
`autoshow` yet. `the-parts-of-a-song` and `better-ears-for-songs` are no longer on the list
(done or renamed): the parts of a song should be there to read.

Done looks like, added: each of the seven rules has its own test on a made score. One test
goes the real way: a song file through the show maker's thread to cues in the editor, then
asserts the four checks in "Done when". A UI test in `ui_tests/music_tests.rs` picks each
mood by its name and sees the cue count change; *Try another* gives other cues and the same
seed gives the same cues. A test that a fade with `ease` unset reads as before, so old shows
play the same.

UI/UX:
- Where: Perform, on the soundtrack card beside *Make the show again*. Three words to pick
  from, *Calm*, *Lively*, *Wild*, as one row of choices with *Lively* chosen at first, and
  *Try another* next to it.
- A beginner presses one button and gets a show. The plan is shown, not explained: the song
  strip is tinted by part and each part carries its word ("quiet", "big"), so the person
  sees that lumap found the chorus.
- For an expert: hover on a part gives its scene, its three colours, the seed and the bar
  numbers; the seed can be typed.
- *Show maker style* (old or new) is a choice for one version only: put it in the fold of
  the soundtrack card, with "Old style goes away in the next version" beside it.
- Making a show again over hand work asks first, as today. It is one undo.
- Failures: no parts found in the song: it still makes a show, and says "lumap could not
  hear this song's parts, so it changes every 8 bars." No surfaces: the button is greyed
  with the reason and the step that fixes it.
- Safety: the hush is darkness, the hit after it is not full white and no more than one hit
  in any third of a second; the flash test (`generator/flash_tests.rs`) gets a case for a
  made show at 180 beats a minute.
- In a show: making or changing the plan is not offered while live.
- Frame time: the plan is made on the show maker's thread; nothing is added per frame
  except the eased fade, which is one multiply.
- Docs: `docs/perform/show-maker.md`; CHANGELOG.

Split when taken: 1. changes finish on the beat and fades ease (rule 6: small, wanted
alone); 2. the `Plan` type, kept in the project, fed by the old groups; 3. rules 1 to 5 and
7; 4. moods, *Try another* and the tinted strip.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/show-maker.md` -- automatic show planning, song structure, and transitions.
  - `docs/perform/music.md` -- soundtrack, tempo/metre strip, markers, and live music edits.
  - `docs/perform/cues.md` -- Perform Storyboard / Cue list workflow and transitions.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
