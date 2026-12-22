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
