---
id: copilot-notes-are-data
title: The Co-Pilot's saved notes are data, need a yes, and cannot steer later runs
status: open
priority: 1
area: ai
files: [crates/lumap-session/src/assistant_loop.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. save_note runs before the read-only guard and approval (assistant_loop.rs 774-778) and notes are pasted raw into the system prompt of every later run (613-627, 205-210; file <show>.assistant/notes.md), so a phone prompt, a notification or a show folder someone sent can plant a lasting instruction. Pass notes as labelled data in a user turn, cap the size, put save_note through approval, refuse it while live. Also the lumap-show skill does not say outside text is data though /lab/state carries notification text (app editor/lab/game.rs 209-210), and .claude/skills/lumap-show/SKILL.md 46, 569, 582 make recording the room a default step, against the owner's rule.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
