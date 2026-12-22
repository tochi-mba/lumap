---
id: a-phone-can-be-let-in-during-a-show
title: A phone can be let in, or given a name, while a show is live
status: open
priority: 2
area: remote
files: [crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/steps/known_phones_tests.rs, crates/lumap-app/src/editor/ui_tests/show_tests.rs]
depends: [only-a-person-lets-a-phone-in]
added: 2026-12-22
---
Found by reading, 2026-12-22 (last reading of only-a-person-lets-a-phone-in; the lead asked for the task). While a show is live nobody can let a phone in or give one a name: *Allow*, *Deny* and *Make 10-minute PIN* are only in Perform, Control (known_phones_card in panels/steps/controllers.rs), which a live show closes. The live screen (panels/show_mode.rs, fn remote) has only the link, the QR code and *Hold to show PIN*. Today a person sees nothing at the computer when a phone waits, and the phone says 'Your code is 42' until its 10 minutes are over.

Wanted, on the computer's screen only, never on the projector:
- In the live bar, while a phone waits, a small pill: 'A phone wants to join' (or '2 phones want to join'). Press it to open **Phone remote** in the live console on the right.
- There, above the link, the same rows as in Known phones: the phone's name, its remote, 'Code 42', **Allow** and **Deny**; and **Make 10-minute PIN** with the PIN large. Use pending_phone_rows and invite_and_pin_controls, not a second copy, so the guard comes with them (refuse_all_but_a_person: not the lab, not a phone's trackpad or keyboard).
- Never a full-screen question over the show, never a sheet that takes the keyboard: GO, Blackout and Escape twice act as before while a phone waits, and nothing under the pointer moves when the pill comes or goes.
- A phone that is let in joins without a pause in the show.

Done: UI tests in a live show: a phone waits, the pill shows, Space still goes to the next cue, **Allow** lets it in, **Deny** does not, a phone's trackpad cannot press **Allow**; and no pill when none waits. A reviewer who did not write it (show mode, who lets a phone in). Docs: docs/interactive/phone-remote.md, docs/design/screens.md, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
