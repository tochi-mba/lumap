---
id: lab-cannot-press-yes-for-a-person
title: The lab's own clicks cannot press Yes, Approve or Allow for a person
status: open
priority: 2
area: security
files: []
depends: []
added: 2026-12-22
---
Found while writing remote-keyboard-cannot-press-yes-in-lumap, 2026-12-22, by reading. A program that drives lumap through the lab (POST /lab clicks and keys, crates/lumap-app/src/editor/lab/plugin.rs) can press the companion's Yes, do it, the Co-Pilot's Approve, Allow for a waiting phone, Record now and Install and restart. The questions of a show and of a phone's web page already refuse it: refuse_all_but_a_person in crates/lumap-app/src/editor/web_page_ui.rs. First decide which of them a test on the real rig needs the lab to press (a recording has its own lab step), then refuse the rest the same way and say so in the lab's answer. Done: one test per control, through the lab's own requests. Docs: the lab's page under docs/developers, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
