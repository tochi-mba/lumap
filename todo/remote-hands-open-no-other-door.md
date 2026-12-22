---
id: remote-hands-open-no-other-door
title: A phone's trackpad cannot turn on what gives something away
status: open
priority: 2
area: security
files: []
depends: []
added: 2026-12-22
---
Found while writing remote-keyboard-cannot-press-yes-in-lumap, 2026-12-22, by reading. Controls that answer no question but give something away still take a click or key that came through the remote's trackpad or keyboard: making an invitation or a ten-minute PIN and reading its code (crates/lumap-app/src/editor/panels/steps/controllers.rs, invite_links.rs), the switches Let phones move the pointer and Allow remote keyboard (the one can turn on the other), sending room photos to Claude and Use these notes (crates/lumap-app/src/editor/panels/assistant.rs), the companion's camera access, and Record shows through the camera in the settings. Decide which of them wait for the computer's own mouse or keyboard, and use is_a_phone from crates/lumap-app/src/editor/web_page_ui.rs as the approvals do. Turning any of them off must always work. Done: one test per control over the remote's real socket. Docs: docs/interactive/phone-remote.md, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
