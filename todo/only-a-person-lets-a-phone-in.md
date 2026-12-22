---
id: only-a-person-lets-a-phone-in
title: A program with the full link's token cannot let a phone in or remove one
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/phones/http.rs]
depends: []
added: 2026-12-22
---
Found by reading, 2026-12-22 (second reading of friends-are-here-cannot-be-ended-by-a-program). handle_phones_admin asks only for the Full role, so a program that holds the full link's bare token may POST /api/phones/allow, /remove and /party-over. D12 says a program may not approve an ask. With a Full or Show invitation that is still open, such a program can redeem it, allow itself, and is then a remembered phone: it passes for a person everywhere D12 is kept (Friends are here, the companion's yes). Wanted: allow (and remove) only from a remembered Full phone or the computer, with the reason in words for a plain link; the caller phone is already handed to handle_phones_http. The phone page's own scripts use none of the three, so no owner's phone loses a button. Done: HTTP tests with the bare token (refused) and a remembered Full phone (let in). UI/UX: none on the page; Allow stays on the computer. Docs: docs/interactive/phone-remote.md, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, only-a-person-lets-a-phone-in): Written 2026-12-22, not built or run: see docs/plans/untested/only-a-person-lets-a-phone-in.md. Remove and Party's over stay open to a full link, by the lead's decision: a-program-cannot-remove-the-owners-phone.

Note (2026-12-22, last reading): Lead: this, its sister and the approvals branch (companion-yes-needs-the-owner, remote-keyboard-cannot-press-yes-in-lumap) land together as one set, never alone. Last reading: READY. The one merge list is in docs/plans/untested/only-a-person-lets-a-phone-in.md, 'Merging with the approvals branch'.
