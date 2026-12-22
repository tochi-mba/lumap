---
id: the-lab-cannot-make-a-phone-a-pin
title: The lab or a phone's pointer cannot make a PIN or an invite link in lumap's window
status: open
priority: 2
area: security
files: [crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/steps/invite_links.rs]
depends: []
added: 2026-12-22
---
Found by reading, 2026-12-22 (while writing only-a-person-lets-a-phone-in; decision D12: a program is not a person). In the Known phones card (crates/lumap-app/src/editor/panels/steps/controllers.rs, `invite_and_pin_controls`, and invite_links.rs, `make_button`) *Make 10-minute PIN*, *Make an invite link*, *Copy invite link* and *Hold to show PIN* take any click. The lab can click them and read what they show, so a program that has the lab can make a Full PIN, type it at `/api/pair` and be a remembered phone, which passes for a person. *Allow* already refuses it (`refuse_all_but_a_person`). Use the same guard on the buttons that make or show one; closing a link stays open to all. Done: UI tests with the lab's hand and a phone's pointer (nothing made, and the reason said), and a person's click as before. Check first whether the lumap-show skill or a lab test makes a PIN this way. Docs: docs/developers/lab.md, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, second reading of only-a-person-lets-a-phone-in): commit a61bfdd1 (remote-keyboard-cannot-press-yes-in-lumap, another branch, not landed) puts `refuse_all_but_a_person` on *Make 10-minute PIN*, *Make an invite link* and *Hold to show PIN*. When it has landed, what is left is *Copy invite link* and the text of a PIN or link that is already on the card, which the lab can read. UI/UX: a refused press says why on the status line, as Allow does; no new words.
