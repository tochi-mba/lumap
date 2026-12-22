---
id: a-link-cannot-let-its-own-phone-in
title: A plain Full link cannot press Allow for a phone that waits to join
status: open
priority: 1
area: security
files: [crates/lumap-control/src/web/phones/http.rs, crates/lumap-control/src/web/batch7_routes.rs]
depends: []
added: 2026-12-22
---
Found by reading, nothing run. POST /api/phones/allow asks only for the Full role (handle_phones_admin in web/phones/http.rs), not for a phone that joined. A program that holds the bare Full token and an open Show or Full invitation can redeem it, read the waiting request in GET /api/phones, allow itself, and from then on count as a person's phone: it may start a recording and say yes for the owner. Done: Allow needs a phone that joined (or the computer), a plain link gets 403 with the reason, Deny stays open to it, and a test does the whole round through the real requests.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
