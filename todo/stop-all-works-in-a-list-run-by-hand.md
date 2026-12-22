---
id: stop-all-works-in-a-list-run-by-hand
title: Stop all can be pressed after a GO by hand, so a bumped projector can be put back mid-show
status: open
priority: 2
area: app
files: [crates/lumap-app/src/editor/panels/steps/bus.rs, crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-app/src/editor/put_back.rs, crates/lumap-session/src/state/ambient.rs, crates/lumap-app/src/editor/ui_tests/show_tests.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the second readers of crew 3's changes; checked by reading the code then, nothing was run.

**What is true today.** Two places answer "does a show run?" differently, and a list stepped by hand falls between them.
- `show_has_the_room` (`crates/lumap-session/src/state/ambient.rs` 236) says yes after a GO on any cue but the last: its `part_way` needs only `cues.since` and a cue after this one. `wall_can_be_borrowed` (232) is then false in a live show.
- *Stop all* (`panels/steps/bus.rs` 136) looks at `transport`, a running fade and the countdown. `transport` is `None` when no cue follows on by itself and no music plays, so once the fade is over the button is grey and says "Nothing is running".
- *Put it back* (`panels/show_mode.rs` 186) is grey for the first reason and says "Stop the show first: the surfaces cannot move while it runs."

**What a person meets.** They run a show by hand, press GO on cue 2 of 5, and somebody knocks the projector. *Put it back* tells them to stop the show, and *Stop all* tells them nothing is running. The ways left are GO to the last cue, leaving show mode, or `/cue/stop` from OSC or a MIDI button.

**Done looks like.** *Stop all* can be pressed whenever a show has the room, so whenever *Put it back* asks for it. Make it one question in the session crate that the button reads, not a second copy of the rule in the panel. Pressed on a held cue it does what `cue_stop` does today: the look stays, GO carries on with the next cue. After it *Put it back* can be pressed. Its own steps, the repair and the way back into the list are not changed.

**How it is proved.** A UI test through the real panels, beside those in `ui_tests/show_tests.rs`: a live show of three cues with no follow-on and no music and a projector with a scan; GO; let the fade end; *Stop all* is enabled and *Put it back: every projector* is not; press *Stop all*; now it is the other way round. The same on the last cue (the room is already given back) and with an empty list: *Stop all* stays grey. The test must fail on today's code.

**UI/UX.** No new control. The hover of *Stop all* keeps its words; "Nothing is running" shows only when *Put it back* would not ask for a stop. Look at what the ambient scene does then: a list that was stopped has given the room back, so a scene that is switched on may come up over the look. If it does, the hover says so. Blackout works throughout. The phone's and OSC's stop already work; they do not change.

**Goes with.** `show-stop-save-and-crash` changes the same button (*Take it back*). Agree who goes first.

**Dangerous kind: yes** (show mode). Build it, run it, and have it read by somebody who did not write it before it lands.

## Docs & ADRs to update

- `docs/perform/go-live.md` (the safety bus) and `docs/rig/alignment.md` (*Put it back* in a live show): one line each on stopping first.
- `CHANGELOG.md` under Fixed, and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: none expected.
