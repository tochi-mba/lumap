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

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
