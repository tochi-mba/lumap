---
id: after-first-light-tomorrow
title: After first light: the Kept page says how to see it again tomorrow, and a reopened show lights the wall
status: open
priority: 1
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. The Kept page's one bright button opens the full editor and never says the wall plays only while lumap is open, or how to get it back tomorrow (words.rs 247-250). A show opened from Recent shows appears to leave the wall dark (from the call sites of open_placed_outputs; confirm), and the switch is 'Output: Off' under 'Output & Wall Routing' (output_pill.rs 49, 272). Save on an untitled show offers show.lumap.toml with no folder (dialogs_io.rs 85, mod.rs 912), unlike first light's own save. 'Go to Rig' on a camera error opens the projector stage (shell_chrome.rs 382); welcome 'Scan my room' scans into the demo or does nothing on an empty show (frame_actions.rs 511); 'Start fresh instead' is forgotten at restart (start.rs 846). Done: Kept has 'Play it on the wall now' and one line on tomorrow; opening a show whose projector is there asks 'Put it on the wall?'; Save offers the show's name in Documents/lumap; each button goes where it says; UI tests.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
