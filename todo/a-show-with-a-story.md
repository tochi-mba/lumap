---
id: a-show-with-a-story
title: The show maker plans the whole song first: one idea per part, three colours, darkness before the big moment
status: open
priority: 2
area: music
files: [crates/lumap-core/src/autoshow/mod.rs, crates/lumap-core/src/autoshow/looks.rs, crates/lumap-core/src/cues.rs]
depends: [looks-on-the-beat, the-parts-of-a-song, every-surface-knows-its-part]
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
**Needs.** `looks-on-the-beat` and `the-parts-of-a-song`; better with `better-ears-for-songs`.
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
