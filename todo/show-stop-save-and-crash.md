---
id: show-stop-save-and-crash
title: Show: Stop can be taken back, saving never keeps a blackout, and after a crash the wall holds black and asks
status: open
priority: 1
area: app
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. 'Stop all' cannot be taken back: the scrub and Resume are refused once stopped (state/music.rs 300-305, 400) and GO jumps the song to the next part; Space after Pause skips to the next part (music.rs 90-91). Ctrl+S during a show, or Save at closing after one, writes the live state into the file: blackout, faded-out layers, paused films (session.rs 121, project/mod.rs 219, control.rs 158); /output/.../enabled sent live is written too. A restart during a party returns the person's own show, not live (comeback.rs 32); a non-graphics panic ends the show with the desktop on the wall (recover.rs 189); a resumed cue restarts from its start after 25-30 s frozen (recover.rs 59, watchdog.rs 16). A projector unplugged mid-show is one line of small grey status the next status replaces (displays.rs 320, show_mode.rs 363). Keep this show pressed early keeps the placeholder; the show made to the songs replaces it without marking it unsaved and the end asks nothing (party.rs 601, 618; session party.rs 418, 390, 236). A cue stores levels only: no address for a surface's content, level, master or blackout (cues.rs 127; see cues-remember-each-lamp). Split when taken: stop/resume; save writes the show as designed, not as it stands live; recovery holds black, not the desktop or a frozen picture, asks 'Carry on from here?' on the laptop, and after a yes resumes at the clock; unplug is a notice that stays; Keep this show keeps the show on the wall.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22; `files:` is empty, fill it when taken)

- Transport: `crates/lumap-session/src/state/music.rs`; the buttons GO, Back, *Stop all* in `crates/lumap-app/src/editor/panels/steps/bus.rs`.
- Saving: `crates/lumap-session/src/state/session.rs`, `control.rs`, `crates/lumap-core/src/project/mod.rs`.
- Coming back: `crates/lumap-app/src/editor/comeback.rs`, `crates/lumap-session/src/recover.rs`, `watchdog.rs`.
- A projector unplugged: `crates/lumap-app/src/editor/displays.rs`, `panels/show_mode.rs`.
- The party: `crates/lumap-app/src/editor/party.rs` (`KEEP`, "Keep this show..."), `crates/lumap-session/src/party.rs`.
- Tests to extend: `ui_tests/show_tests/`, `live_safety_tests.rs`, `party_tests.rs`, `autosave_tests.rs`. Guide: `docs/perform/go-live.md`, `docs/perform/when-something-fails.md`, `docs/perform/party.md`.
- Read from the code, not run: try each fault first and strike what is not true. Every part touches show mode or a person's files, so each needs a reviewer who did not write it.

## UI/UX, part by part

1. Stop and resume. After *Stop all* the same place offers *Take it back* for 10 s (and Ctrl+Z): the cues and the song go on from where they were. After that, *Start again from here* and the scrub work on a stopped show. Space after Pause resumes, it does not skip. The status line says what happened: "Stopped at 1:42. Take it back?"
2. Save writes the show as designed. Ctrl+S during a show saves the design, not the live state: blackout, faded layers, paused films and values sent live by a controller are not written. If the person changed something on purpose while live (moved a corner), that is kept. One line after saving in a show: "Saved. Blackout and live fades are not part of the file."
3. A crash comes back black and asks (decided, D6; this to-do owns the rule and lost-device-on-the-real-rig and cues-edit-fast-and-keep-hand-work cite it). After a crash or a lost projector the wall holds black, never the desktop and never a frozen picture. Coming back, lumap asks on the laptop only, "lumap closed during the show. Carry on from here (1:42)?" and one key says yes (Enter; *Carry on* / *Stay here*, Escape is "not now"). Nothing goes live by itself. Once the answer is yes, a resumed cue goes on at the clock, not from its start.
4. A projector unplugged mid-show is a notice that stays until dismissed, in words and with a shape, not small grey text: "Projector Left is gone. The show goes on at the others. Plug it in and it comes back." It never takes the focus or opens a dialog over the show controls.
5. *Keep this show...* keeps what is on the wall: pressed early, it keeps the show made to the songs once that exists, and says so ("Kept as Party 22 December"). Replacing the placeholder marks the show unsaved; the end of the party asks "Keep tonight's show?" *Keep* / *Let it go*.

For all: nothing of these messages is drawn on a projector; blackout works in every state, including while recovering; every button has a unique accessible name and a key; the phone remote's host page shows the same stopped and recovered states (`crates/lumap-control/src/web/wire.rs`) and can press *Take it back*. CHANGELOG: one line per part under Fixed.

## Done looks like

Per part, a test through the real way in: UI tests press *Stop all* then *Take it back* and read the song's place; press Ctrl+S under blackout and read the saved file from disk; a session test kills and restarts the fake show and finds black, then the clock; a UI test unplugs a fake display and reads the notice two status changes later; a party test presses *Keep this show...* early and reads the kept file.

The last sentence (a cue stores levels only) is cues-remember-each-lamp's work, not this task's.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D6 decided and written into item 3: the wall holds black after a crash or a lost projector (never the desktop or a frozen picture); the laptop asks 'Carry on from here?' and one key says yes. This replaces 'comes back live' and '*Go on* taken by itself after 10 s'. This to-do owns the rule.

Note (2026-12-22, worktree-agent-afe5f9aad0b23d4f6): Which display a lost projector's picture may go to in a live show, after right-projector-after-a-restart (read, not run). Agreed by the lead (D6): after a crash or an unattended start a show with a mark waits dark until its own display is known or a person presses. Accepted for now, cases where the picture can still reach another display by itself while live: (1) a show with no mark, live from its first frame, goes by name, place and size once the reading is over (Desk::by_name in crates/lumap-session/src/displays/settle.rs). (2) A swap within the 2 s between two looks to a monitor with the same name, place, size and scale is not noticed (LOOK_EVERY in crates/lumap-session/src/displays.rs, take_displays in crates/lumap-app/src/editor/displays.rs). (3) The mark is the model and the connection, with no serial number, so another projector of that model on that connection is taken for the same (Get-Mark in crates/lumap-sources/src/live_input/display_id.rs). (4) A party puts a projector that never had a display on the first free one: a person plugged it in at a party (place_new_projectors in settle.rs, follow_a_late_projector in crates/lumap-app/src/editor/party.rs). (5) A playlist's next show keeps a picture on the display the last show had it on, when both name the projector alike and the next show's own display is not there (adopt_displays in crates/lumap-session/src/displays/book.rs, play_next_show in crates/lumap-app/src/editor/playlist.rs). The Windows desktop on the wall after a replug is a-display-that-appears-live-is-covered-at-once.
