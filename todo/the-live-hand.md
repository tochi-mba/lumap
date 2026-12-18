---
id: the-live-hand
title: The live hand: hold here, next part, calmer, bigger, plain light, black with the music on
status: open
priority: 2
area: music
files: [crates/lumap-core/src/cues.rs, crates/lumap-session/src/state/music.rs, crates/lumap-sources/src/jukebox.rs, crates/lumap-app/src/editor/panels/steps/bus.rs, crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-control/assets/remote.js]
depends: []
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
- **Black, music on** beside *Panic blackout*, which also silences the song today. When the player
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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
