---
id: show-stop-save-and-crash
title: Show: saving never keeps a blackout, and after a crash the wall holds black and asks
status: open
priority: 1
area: app
files: []
depends: []
added: 2026-12-22
---
Done 2026-12-22: *Stop all* can be taken back for 10 s, then started again from its place (`crates/lumap-session/src/state/stopped.rs`, the buttons in `panels/steps/scrub.rs`). What is left of that part is under 1 below.

Audit 2026-12-22, read from the code, not run. Space after Pause skips to the next part (music.rs 90-91). Ctrl+S during a show, or Save at closing after one, writes the live state into the file: blackout, faded-out layers, paused films (session.rs 121, project/mod.rs 219, control.rs 158); /output/.../enabled sent live is written too. A restart during a party returns the person's own show, not live (comeback.rs 32); a non-graphics panic ends the show with the desktop on the wall (recover.rs 189); a resumed cue restarts from its start after 25-30 s frozen (recover.rs 59, watchdog.rs 16). A projector unplugged mid-show is one line of small grey status the next status replaces (displays.rs 320, show_mode.rs 363). Keep this show pressed early keeps the placeholder; the show made to the songs replaces it without marking it unsaved and the end asks nothing (party.rs 601, 618; session party.rs 418, 390, 236). A cue stores levels only: no address for a surface's content, level, master or blackout (cues.rs 127; see cues-remember-each-lamp). Split when taken: the rest of stop/resume; save writes the show as designed, not as it stands live; recovery holds black, not the desktop or a frozen picture, asks 'Carry on from here?' on the laptop, and after a yes resumes at the clock; unplug is a notice that stays; Keep this show keeps the show on the wall.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22; `files:` is empty, fill it when taken)

- Transport: `crates/lumap-session/src/state/music.rs`, `stopped.rs`; the buttons GO, Back, *Stop all* in `crates/lumap-app/src/editor/panels/steps/bus.rs`.
- Saving: `crates/lumap-session/src/state/session.rs`, `control.rs`, `crates/lumap-core/src/project/mod.rs`.
- Coming back: `crates/lumap-app/src/editor/comeback.rs`, `crates/lumap-session/src/recover.rs`, `watchdog.rs`.
- A projector unplugged: `crates/lumap-app/src/editor/displays.rs`, `panels/show_mode.rs`.
- The party: `crates/lumap-app/src/editor/party.rs` (`KEEP`, "Keep this show..."), `crates/lumap-session/src/party.rs`.
- Tests to extend: `ui_tests/show_tests/`, `live_safety_tests.rs`, `party_tests.rs`, `autosave_tests.rs`. Guide: `docs/perform/go-live.md`, `docs/perform/when-something-fails.md`, `docs/perform/party.md`.
- Read from the code, not run: try each fault first and strike what is not true. Every part touches show mode or a person's files, so each needs a reviewer who did not write it.

## UI/UX, part by part

1. The rest of stop and resume. The session side exists (`Editor::can_take_back_stop`,
   `take_back_stop`, `stopped_place`, `start_again_from_stop`); these are only their other ways in.
   - Ctrl+Z takes a stop back too, in a live show as well: in `shortcuts.rs`, before
     `self.editor.undo()`, try `take_back_stop`. Not inside `Editor::undo`: panels call that in
     loops for their own "Undo that", and the assistant calls it too, and neither may start a show
     again. An edit made after the stop is undone first (compare `history.recorded()`).
   - Space after Pause resumes, it does not skip: `shortcuts.rs` and the projector window's Space
     in `outputs.rs` both call `cue_go_with_countdown(None, ..)`; when the show is paused (not
     when it waits for GO) they call `resume_show`. Not inside `cue_go_with_countdown`: the phone's
     GO button names the cue it runs.
   - The phone remote's host page shows "Stopped at 1:42" and can press *Take it back*
     (`crates/lumap-control/src/web/`), with an address for controllers if one is wanted
     (`/cue/stop` has none that answers it).
2. Save writes the show as designed. Ctrl+S during a show saves the design, not the live state: blackout, faded layers, paused films and values sent live by a controller are not written. If the person changed something on purpose while live (moved a corner), that is kept. One line after saving in a show: "Saved. Blackout and live fades are not part of the file."
3. A crash comes back black and asks (decided, D6; this to-do owns the rule and lost-device-on-the-real-rig and cues-edit-fast-and-keep-hand-work cite it). After a crash or a lost projector the wall holds black, never the desktop and never a frozen picture. Coming back, lumap asks on the laptop only, "lumap closed during the show. Carry on from here (1:42)?" and one key says yes (Enter; *Carry on* / *Stay here*, Escape is "not now"). Nothing goes live by itself. Once the answer is yes, a resumed cue goes on at the clock, not from its start.
4. A projector unplugged mid-show is a notice that stays until dismissed, in words and with a shape, not small grey text: "Projector Left is gone. The show goes on at the others. Plug it in and it comes back." It never takes the focus or opens a dialog over the show controls.
5. *Keep this show...* keeps what is on the wall: pressed early, it keeps the show made to the songs once that exists, and says so ("Kept as Party 22 December"). Replacing the placeholder marks the show unsaved; the end of the party asks "Keep tonight's show?" *Keep* / *Let it go*.

For all: nothing of these messages is drawn on a projector; blackout works in every state, including while recovering; every button has a unique accessible name and a key; the phone remote's host page shows the same stopped and recovered states (`crates/lumap-control/src/web/wire.rs`) and can press *Take it back*. CHANGELOG: one line per part under Fixed.

## Done looks like

Per part, a test through the real way in: UI tests press *Stop all* then Ctrl+Z and read the song's place, and Pause then Space; press Ctrl+S under blackout and read the saved file from disk; a session test kills and restarts the fake show and finds black, then the clock; a UI test unplugs a fake display and reads the notice two status changes later; a party test presses *Keep this show...* early and reads the kept file.

The last sentence (a cue stores levels only) is cues-remember-each-lamp's work, not this task's.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D6 decided and written into item 3: the wall holds black after a crash or a lost projector (never the desktop or a frozen picture); the laptop asks 'Carry on from here?' and one key says yes. This replaces 'comes back live' and '*Go on* taken by itself after 10 s'. This to-do owns the rule.
