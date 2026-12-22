---
id: the-first-phone-is-told-how-to-get-a-name
title: The QR code for the Full remote says that a scanned phone has no name yet, and how to give it one
status: open
priority: 1
area: remote
files: [crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-app/src/editor/ui_tests/control_tests.rs]
depends: []
added: 2026-12-22
---
Found by reading, 2026-12-22 (second reading of only-a-person-lets-a-phone-in). An owner picks *Full remote*, scans the code and gets the bare link: the phone runs the room but is not remembered. It cannot end *Friends are here*, say yes to the companion, work a window or let another phone in, and with a-recording-starts-only-from-a-person it cannot record. Each refusal on the phone says how to get a name; the screen with the code does not, so every owner meets the refusals first.

Do, in `pairing_code`, only for the Full remote, one small weak line under the QR code, no new control: "This code lets a phone in until lumap closes. To say yes, record or work a window from it, give it a name: press Make 10-minute PIN and type the PIN on the phone, under More, This phone."

`show_mode.rs` shows the same code but neither *Make 10-minute PIN* nor *Allow* (`known_phones_card` is only in Perform, Control), so during a show nobody can name a phone or let a waiting one in. There the line ends "... : after the show, press Make 10-minute PIN under Perform, Control." Whether *Allow* belongs in show mode is the lead's to decide; do not add it here.

Done: UI tests that the line shows for Full in both places and for no other remote. UI/UX: the one line above. Docs: docs/interactive/phone-remote.md, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: docs/interactive/phone-remote.md.
- UI copy, glossary & validation: `site/` regenerated with `cargo xtask docs`.
- Architecture Decision Record (ADR / Plans): none expected.

Note (2026-12-22, last reading): Say where on the phone: This phone is under the Room tab, More, so the line ends 'under Room, More, This phone.', as the companion's card on the phone has it (remote.html). Put the same into the empty Known phones card (known_phone_rows). That card's words are also wrong for two links: the page hides This phone from Show operator and Game pad (more-phone, data-roles "full room guest"), so for those say 'press Make an invite link and open it on the phone'. And Make 10-minute PIN makes a PIN for the remote chosen above, a guest's until Full remote is chosen: a phone that should let others in or record needs Full remote chosen first. controllers.rs has 980 lines once the approvals branch is in: put new code in a file beside it. Letting a phone in during a show is a task of its own: a-phone-can-be-let-in-during-a-show.
