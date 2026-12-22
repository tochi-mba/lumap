---
id: lab-cannot-press-yes-for-a-person
title: The lab's own clicks cannot press Yes, Approve or Allow for a person
status: open
priority: 1
area: security
files: []
depends: []
added: 2026-12-22
---
Found while writing remote-keyboard-cannot-press-yes-in-lumap, 2026-12-22, by reading; the list completed in its second reading. **Decided by the lead, 2026-12-22: the lab is a program, not a person (D12), and this is to be closed soon.** A program that drives lumap through the lab (`POST /lab`, clicks and keys: crates/lumap-app/src/editor/lab/plugin.rs adds them to the frame's own events) presses these today, because they ask only `is_a_phone`:

- **Yes, do it**, and a typed "yes" sent with Enter or Send, in the companion's box (panels/steps/companion_tell_ui.rs)
- **Approve** and **Allow photos & approve** on the Co-Pilot's card (panels/assistant.rs)
- **Allow** for a phone that waits to join (panels/steps/controllers.rs)
- **Record now** (panels/steps/record.rs), **Record show** (panels/show_mode.rs), the **R** key (record/app.rs), and the lab's own `Action::Recording` step (lab/act.rs), which presses nothing
- **Install and restart** (panels/status_bar.rs, panels/settings.rs), **Save and install** and **Install without saving** (panels/dialogs.rs)

It cannot press these, which already use `refuse_all_but_a_person` (crates/lumap-app/src/editor/web_page_ui.rs): the questions of a show and of a phone's web page, turning on **Let phones move the pointer** or **Allow remote keyboard**, **Make an invite link**, **Make 10-minute PIN**, **Hold to show PIN**, turning off beam dimming or the quiet hours. The others named in remote-hands-open-no-other-door are open to it too: close them with the same call.

First decide whether a test on the real rig needs the lab to record (D2: a recording starts only from a person); then refuse the rest the same way, in the lab's answer too. Done: one test per control, through the lab's own requests. Docs: the lab's page under docs/developers, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, the last reading): Decided by the lead: the lab's own `recording` action (`Action::Recording`, lab/act.rs) stays, the accepted exception on the rig. Everything else in the first list is to be closed, the lab's click on Record now, on Record show and the R key included. A guest's No is accepted as it is for now.
