---
id: osc-blackout-first-and-says-no
title: OSC: faders coalesced, cue state sent back, a list of what was refused; MIDI comes back; keys are kept
status: open
priority: 1
area: control
files: [crates/lumap-session/src/state/osc_queue.rs, crates/lumap-app/src/editor/panels/status_bar.rs, crates/lumap-app/src/editor/panels/steps/osc_addresses_tests.rs, crates/lumap-control/src/midi.rs, crates/lumap-control/src/web/auth.rs, crates/lumap-control/src/web/mod.rs]
depends: []
added: 2026-12-22
---
What is left of the audit of 2026-12-22 (the show programmer and developer). Written on
2026-12-22 with tests through the real UDP server that have NOT been run yet, and
`docs/reference/osc.md` not yet made again: see
`docs/plans/untested/osc-blackout-first-and-says-no.md`. Written: `/show/blackout` runs first and is never
let go, GO, Back, stop, pause and resume run in the frame they arrive
(`crates/lumap-session/src/state/osc_queue.rs`); a refused message is counted, said on the
status line and on the OSC card, and answered on `/lumap/error` at most once a second;
`OSC_ADDRESSES` gained the 33 addresses it lacked and
`crates/lumap-app/src/editor/panels/steps/osc_addresses_tests.rs` fails when the code names
one that is not in it.

Still to do, each a change of its own (split when taken):

1. Faders coalesced per address: of many values for one address waiting in the queue only
   the newest need run. Today 64 run a frame in order and the oldest past 4,096 are let go.
   The test `a_flood_of_osc_runs_a_bounded_number_each_frame_and_keeps_the_rest_in_order`
   counts every one, so it changes with this.
2. `/cue/active` and `/cue/next` go to the feedback address when the cue changes, so a
   control surface can show them. Not in the code. A test that they go out on GO.
3. The refusals as a list: the status bar shows the count next to the OSC link and a click
   opens the last few (today the one line is the status line, which the next message
   replaces, and the OSC card). `Refused` in `osc_queue.rs` keeps only the newest sentence.
   During a show the count is on the live screen's status line, never on the projector.
4. What the table test does not see: a word an inner `match` on one part goes on to name
   (`/ambient/piece/<id>/<what>`, `/ambient/presence/<what>`, `/surface/<id>/crop/<axis>`),
   and the settings of widgets, clocks, pets, the snow dome and the other kinds of content
   that answer through their own code (the page says it does not list them). A list of
   addresses the code itself gives out would end the reading of source text.
5. MIDI is opened once at start and never reopened after an unplug
   (`crates/lumap-control/src/midi.rs`). A controller unplugged and plugged in again works
   without restarting lumap; the controllers card says "Controller unplugged" and then
   "Controller back". A fake MIDI device removed and returned.
6. Remote and MCP keys are made fresh at every start (`fresh_token` in
   `crates/lumap-control/src/web/auth.rs`, and `web/mod.rs`), so scripts and AI client
   set-ups break on each restart. Keys stay the same after a restart, kept in this
   computer's settings, never in the show file or the repository; "New key" (which cuts off
   every device using the old one) asks first and says so. The remote's key the same across
   two starts and new after "New key". This one needs a reviewer who did not write it.
   Done in `secrets-leave-the-show-file-and-the-rules-panel` (it owns where keys live), not here.

Words to update with each: `docs/perform/control.md`, `docs/rig/controllers.md`,
`docs/interactive/phone-remote.md` and `docs/developers/mcp.md` for the keys,
`docs/reference/troubleshooting.md`, `CHANGELOG.md`.

## Docs & ADRs to update

- User documentation pages: `docs/perform/control.md`, `docs/reference/osc.md` (through
  `OSC_ADDRESSES` and `cargo xtask reference`), `docs/rig/controllers.md`,
  `docs/interactive/phone-remote.md`, `docs/developers/mcp.md`,
  `docs/reference/troubleshooting.md`.
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): none expected, unless where the keys are kept is a decision of its own.
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U2: 'keys kept across restarts' belongs to secrets-leave-the-show-file-and-the-rules-panel; item 5 points there. (Item 6 in the list above, since the list was rewritten.)
