---
id: the-live-hand
title: The live hand: hold here, next part, calmer, bigger, plain light, black with the music on
status: open
priority: 2
area: music
files: [crates/lumap-core/src/cues.rs, crates/lumap-session/src/state/music.rs, crates/lumap-sources/src/jukebox.rs, crates/lumap-app/src/editor/panels/steps/bus.rs, crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-control/assets/remote.js]
depends: [a-show-with-a-story]
added: 2026-12-15
---
The plan: The live hand.

**What.** Five big controls for when something goes wrong, or right, in front of people.
**Why the user would notice.** They can save the moment from the keyboard, the phone or a
controller.
**How.** Shown on the safety bus only while a show runs:
- **Hold here**: stay in this part. The song loops its last eight bars through `seek` on the bar
  with a 20 ms join; for outside music only the light holds. Press again to go on at the next bar.
- **Next part**: at the next bar, not at once; the button fills until then.
- **Calmer** and **Bigger**: one step of the plan's budget, from the next beat, back to normal by
  itself at the next part.
- **Plain light**: a still warm wash on the mapped surfaces while song and cues run on unseen;
  press again to rejoin where the song is now. For a wrong look this is better than black.
- **Black, music on** is *Blackout* itself once music-mute-volume-and-songs-that-moved lands (decided, D3: Blackout
  darkens the wall and leaves the music playing; *Stop the show* silences it), so this is no second
  button: check that the bus says the music plays on. When the player
  dies mid-song, the cues keep time on the clock and the bus says "The sound stopped. Lights carry
  on." with *Start it again here*. When another output takes over, say which kind it is and offer
  `sound-delay-that-measures-itself`.
**Files.** `cues.rs`, `music.rs`, `jukebox.rs`, `bus.rs`, `show_mode.rs`, `routes.rs` and
`remote.js`, pad mapping.
**Needs.** Nothing; *Calmer* and *Bigger* need `a-show-with-a-story`.
**Risk and fallback.** Too many buttons: in a narrow window they fold into *More*, with *Plain
light* and black always out.
**Done when.** Fake player: *Hold here* for three rounds then release keeps every later cue on its
bar; *Plain light* for 10 s rejoins at the right part. Each has an address (`/cue/hold_part` and
so on) and a name a screen reader says. **Size** medium. **Value** 4. **Sure** 4.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.

Where it lives (checked 2026-12-22): the safety bus is
crates/lumap-app/src/editor/panels/steps/bus.rs (GO, *Back*, *Stop all*, *Blackout*, *Master*,
*Music level*, *GO guard*); the live console is crates/lumap-app/src/editor/panels/show_mode.rs;
the keys are in crates/lumap-app/src/editor/shortcuts.rs (B is blackout, Space is GO) and B also
works in the projector's own window (crates/lumap-app/src/editor/outputs.rs); the cue transport's
OSC addresses are handled in crates/lumap-control/src/lib.rs (`/cue/go`, `/cue/back`); the
phone remote is crates/lumap-control/src/web/routes.rs with assets/remote.js, tested by
tests/remote/live.test.mjs; UI tests are crates/lumap-app/src/editor/ui_tests/bus_tests.rs and
live_safety_tests.rs. The button is called *Blackout* in the code; "Panic blackout" above was not
found by grep.

UI/UX:
- Where: on the safety bus and the live console, only while a show runs. Before a show they are
  not there (not greyed).
- Exact words: **Hold here**, **Next part**, **Calmer**, **Bigger**, **Plain light**, **Black,
  music on**. While held, *Hold here* reads **Go on** and shows which bar it will leave on;
  *Plain light* reads **Back to the show**. Hover and the screen reader say what each does in
  one sentence ("Stay in this part of the song until you press again").
- A state is never colour alone: the held button carries the word and a ring.
- Mistakes: pressing *Next part* twice does not skip two parts (the second press is ignored
  until the bar comes; say "Already going at the next bar"). *Hold here* with outside music:
  "Only the light holds; lumap cannot loop music it does not play."
- Failure: the player dies mid-song: the bus says "The sound stopped. Lights carry on." with
  *Start it again here*. Another output takes over the sound: say which, in its ordinary name.
- None of these is destructive and none needs a confirmation: a confirmation in front of people
  is the wrong moment. *Plain light* and both blacks are undone by pressing again.
- *Blackout* and the B key must work exactly as before, over every one of these states, and
  lifting blackout returns to the state underneath (held, plain light).
- Nothing of this may draw editor UI on the projector. *Plain light* is content on the mapped
  surfaces only: warm, under full white, faded in over half a second, never a flash.
- Keyboard: each has a key shown on the button (settle them with docs/reference/shortcuts.md so
  none collides with Space, B, Escape). OSC: `/cue/hold_part`, `/cue/next_part`, `/show/calmer`,
  `/show/bigger`, `/show/plain_light`, `/show/black_music_on` (names to settle; list them in
  docs/reference/osc.md). Controller pads: mappable as the other bus actions are.
- Phone remote: the same six on the live page, same words, large enough for a thumb, for the
  roles that may run the show (crates/lumap-control/src/web/roles.rs); a guest link never sees
  them.
- Narrow window: they fold into *More*, with *Plain light* and both blacks always out.
- Guide: docs/perform/console.md and docs/perform/when-something-fails.md; CHANGELOG under
  Added.

Done looks like, added: a UI test in bus_tests.rs finds each button by name only in a live show,
presses each and reads its held words; live_safety_tests.rs shows B still blacks out and comes
back over *Plain light* and *Hold here*; a test in tests/remote/live.test.mjs presses each from
the phone; an OSC test sends each address.

Split when taken:
1. *Plain light*, and Blackout leaving the music on (D3; they need nothing else and are the two that save a show).
2. *Hold here* and *Next part* (the song loop and the bar clock; fake player tests).
3. The sound failure words and *Start it again here*.
4. *Calmer* and *Bigger*, after `a-show-with-a-story`.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
  - `docs/perform/music.md` -- soundtrack, tempo/metre strip, markers, and live music edits.
  - `docs/perform/cues.md` -- Perform Storyboard / Cue list workflow and transitions.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-the-live-hand.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D3 decided: Blackout leaves the music playing and Stop the show silences it, so 'Black, music on' is not a second button beside Blackout; reworded, and the button is called Blackout, not Panic blackout. Lost sound: cues keep time on the clock here; music-mute-volume-and-songs-that-moved fixes the 8 s freeze, see there.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs a-show-with-a-story; added to depends.
