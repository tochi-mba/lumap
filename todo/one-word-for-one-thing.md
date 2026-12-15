---
id: one-word-for-one-thing
title: One word for one thing on every screen, and no guidance that is not true
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-session/src/state/readiness.rs, crates/lumap-app/src/editor/placed_check.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs, crates/lumap-app/src/editor/frame.rs, crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-app/src/editor/panels/scan/studio.rs, crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs, crates/lumap-app/src/editor/panels/steps/map_actions.rs, crates/lumap-sources/src/widget/words.rs]
depends: []
added: 2026-12-15
---
The old workspace names (Setup, Map, Step 4) are gone from the screens (2026-12-15).

What is wrong: **Guidance that is not true.**
- Ambient promises "Smart lights" twice (`panels/shell.rs:78, 127`). There is no smart light
  support anywhere in the code.
- "Not saved yet: autosave needs a file" (`state/readiness.rs:407`), and the status bar shows only
  "unsaved". Untitled shows **are** autosaved (`session.rs:67-71`).
- Design says "or jump to Perform", and its button says "Open Ambient" (`shell.rs:90-98, 126`).
  Ambient and Interactive can never be done (`shell.rs:104`) and have no button, so the trail ends
  there.
- "Store cues (`C`)" shows its backticks on screen (`shell.rs:129`).
- A bumped projector is said in a message that lasts 4 seconds (`placed_check.rs:63-66`,
  `shell_chrome.rs:225`), then only in the go-live sheet.
- From the welcome page, **Go live**, **Scan** and **Wall Sim** in the `Ctrl+K` list seem to do
  nothing: `home_frame` does not draw them (`frame.rs:165-224`).
- Ten sentences hold long runs of spaces where a line was joined badly (for example `live.rs:262`,
  `scan/done.rs:153, 201`, five in `scan/studio.rs:218-261`, `scan/walkaround_ui.rs:227`,
  `steps/map_actions.rs:22`).

The plan: One word for one thing.

What: a short list of words, put on every screen and held by a test. Why: a word learned once is
right everywhere. How: **On the wall** (a projector window is open); **Live** only for the locked
show; **Blackout** and **End blackout**; **Room** (a saved spot or mapping); **Songs**; **Setlist**
(several shows); **Assistant**; **Check the picture**; **Put it back**; **Practice wall** (Wall
Sim). Put them in one `words.rs` of constants, and let `cargo xtask check-docs` fail on the old
ones in on-screen strings and on two or more spaces inside a string. Remove the smart lights
promise. Files: `panels/**`, `state/readiness.rs`, `docs/glossary.md`, `xtask`. Risk and fallback: people know the old words, so `Ctrl+K` still finds by them. Done when:
the check passes and the manual uses the same list. Size: medium. Value 3. Sure 4.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.

Note (2026-12-15, doc-links): 2026-12-15, keyword audit: the list of words is docs/terms.json (docs-links-2-one-term-list), which makes the glossary and the app's tooltips; a word renamed here is renamed there, and the old one goes into 'also' so the search and Ctrl+K still find it. Words with two meanings found while reading: stage (Stage view, a game's stage), bar (music, a strip on the screen), window (a mask, a projector window, the app), Arcade (a difficulty, the old launcher), deadzone (a stick) and dead zone (the companion), Companion (the AI Companion, Bitfocus Companion). Same thing, several words: room spot, mapping and Room mappings; wall notice and Wall toast; output and projector; gamma match and blend gamma. The glossary is docs/reference/glossary.md now, not docs/glossary.md.
