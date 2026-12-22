---
id: pairing-pins-of-eight-digits
title: Pairing PINs are eight digits, so many addresses together cannot guess one
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/auth.rs, crates/lumap-control/src/web/phones.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets/remote-link.js, crates/lumap-control/assets/remote-room-walk.js]
depends: []
added: 2026-12-22
---
Found by reading, 2026-12-22 (second reading of role-pin-lockout-is-shared-by-everyone). Needs the lead's yes: people type two digits more. Both PINs are 6 digits and give the Full role. In 10 minutes one address gets 25 guesses at each. 254 addresses get about 1600 at a role PIN (1 in 600; 1 in 380 if they also hold the Room link), and about 6350 at the session's own PIN (1 in 157), which never ends and has no limit over all addresses. That the session PIN changes after 10 wrong ones does not help: every guess is 1 in a million whether it changed or not. A cap over all addresses would let a guest lock the owner out, so length is the cure: 8 digits make it about 1 in 12 000 for both together. Change the three places that make a PIN (auth.rs new and pair_pin, phones.rs issue_role_pin) through one constant, maxlength and the words '6-digit' in remote.html (pin-input, window-pin) and remote-link.js, the 6-digit check in remote-room-walk.js, the app's text in controllers.rs, and show it in two groups of four. A PIN typed with a space between the groups is taken. Done: tests that both PINs are 8 digits, also after a change, and the page tests. Docs: docs/interactive/phone-remote.md, docs/reference/troubleshooting.md, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, only-a-person-lets-a-phone-in): Written 2026-12-22, not built or run (the page tests were): see docs/plans/untested/pairing-pins-of-eight-digits.md.

Note (2026-12-22, last reading): Lead: this, its sister and the approvals branch (companion-yes-needs-the-owner, remote-keyboard-cannot-press-yes-in-lumap) land together as one set, never alone. Last reading: READY. The one merge list is in docs/plans/untested/only-a-person-lets-a-phone-in.md, 'Merging with the approvals branch'.
