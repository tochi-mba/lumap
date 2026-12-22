---
id: keys-that-act-in-a-live-show
title: Decide which keys may act during a live show: M writes into the saved show, R starts a recording
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/shortcuts.rs]
depends: []
added: 2026-12-21
---
Owner's decision (found 2026-12-21; the test live_space_b_a_m_r_ctrl_s_help_wall_sim_and_escape_act_every_other_key_changes_nothing pins today's behaviour). During a live show these keys act: Space GO, B blackout, A ambient scene on or away, M ambient sound on or off written into the saved show with an undo step that cannot be undone live (shortcuts.rs about 401-405), R starts recording at once and a second press within 2 s stops it, Ctrl+S saves, ? / F1 key list, Ctrl+Shift+M Wall Sim, Escape twice leaves. The owner's standing rule is that shows are not recorded unless asked, so a stray R is the concern; M is the only key besides GO and Blackout that changes the saved show mid-show. Decide, change shortcuts.rs, and update the pinned list in the test.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**This is the owner's decision first.** Nothing can be built until the owner says which keys may act live. The choices, so the answer can be one line:
- **R** (start a recording at once): (a) leave it, (b) R asks in the editor window "Record this show?" and a second R within 2 s confirms, (c) R does nothing live; recording is started from the Recording card or the phone only. The owner's rule that shows are not recorded unless asked points at (b) or (c).
- **M** (ambient sound on or off, written into the saved show): (a) leave it, (b) M still mutes live but is not written into the show (it lasts until the show ends), (c) M does nothing live.
- **A**, **Ctrl+S**, **? / F1**, **Ctrl+Shift+M**: left as they are unless the owner says otherwise. Space, B and Escape twice are not in question.

**Where it lives:** crates/lumap-app/src/editor/shortcuts.rs; the pinned list is the four tests `live_space_b_a_m_r_ctrl_s_help_wall_sim_and_escape_act_every_other_key_changes_nothing_part_1` to `_part_4` in crates/lumap-app/src/editor/ui_tests/show_tests/live_keys.rs (the to-do's text names the test without the `_part_N` ending).

**UI/UX, whatever is chosen:**
- A key that is switched off live says so once when pressed, in the editor window only: "R does not record during a show. Use the Recording card." Never on the projector, never a sound in the room.
- The key list (? / F1) shows in a live show only the keys that act live, so the list and the behaviour cannot drift apart; make the list and the handler read one table.
- If R asks: the question is a small line in the editor's top bar, not a sheet that takes the keyboard, so Space and B keep working while it waits; it goes away by itself after 2 s.
- If M is not written into the show: the status bar says "Sound muted until the show ends".
- Blackout always works. docs/reference/shortcuts.md has a column "In a live show".

**Done looks like:** the decision written at the top of this file with its date; shortcuts.rs changed; the four pinned tests updated with a comment that says why the old list was wrong; a test that the key list shown live equals the keys that act live; CHANGELOG.md. A reviewer who did not write it (show mode).

It touches the same file as todo/keys-dead-c-and-sheets-that-eat-escape.md and todo/blackout-always-works.md.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, worktree-agent-a1df391ffb497ee8b): older code still differs from decision D3: M mutes only ambient sound and saves it, Blackout takes the music down, R restarts a game at once

Note (2026-12-22, worktree-agent-a1df391ffb497ee8b): Confirmed by reading: today Blackout silences the songs (toggle_blackout and /show/blackout call sync_music_mute in crates/lumap-session/src/state/), and the ambient sound goes with it. Decision D3 says Blackout darkens the wall and the music keeps playing; Stop the show silences it. Left for this task to change, with the test and the guide.

Note (2026-12-22, worktree-agent-a1df391ffb497ee8b): Save room spot stays open when a phone, OSC or a timer starts a show, and is drawn live once Help or the closing question opens (crates/lumap-app/src/editor/panels/dialogs.rs line 260, 'if state.save_mapping_open'). B is Blackout in its Spot name and Placement reminder boxes there, and the letter is not typed: decided by the lead. The cleaner cure: close it when a show starts from outside, keeping what was typed (mapping_name and mapping_note stay in PanelState), in put_sheets_away, crates/lumap-app/src/editor/shortcuts.rs line 148; with a test.
