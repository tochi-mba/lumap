---
id: a-program-cannot-remove-the-owners-phone
title: A program with the full link cannot remove the owner's remembered phone
status: open
priority: 1
area: remote
files: [crates/lumap-control/src/web/phones/http.rs, crates/lumap-control/src/web/let_in_tests.rs]
depends: []
added: 2026-12-22
---
Found by reading, 2026-12-22 (while writing only-a-person-lets-a-phone-in). `/api/phones/remove` (crates/lumap-control/src/web/phones/http.rs, `handle_phones_admin`) asks only for the Full role, and `GET /api/phones` gives every phone's id to the same caller. So a program with the full link's bare token can remove every remembered phone, the owner's own included, again and again, and can deny every phone that waits. Saying no was left open on purpose; the harm is that the owner's phone is out until somebody goes to the computer. Decide and build one: a bare token may remove Guest and Game phones only; or removing a Full, Show or Room phone takes the same proof as Allow (`may_let_in`). Done: HTTP tests with the bare token (refused for a Full phone, with words) and with a remembered Full phone (done). UI/UX: none on the page, which has no such button. Docs: docs/interactive/phone-remote.md, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, second reading of only-a-person-lets-a-phone-in): priority 1, because the owner's phone is thrown out as often as the program likes, and every "do it on a phone lumap knows" then has no phone. Take the second choice: `may_let_in` for removing a phone that is not a Guest or Game one, and for `/api/phones/deny` too. Deny matters because a program that also has a Full invitation's code can turn the real phone away and wait in its place under the same name; the two digits then differ (a bare token no longer reads them), so a person who compares them still sees it. Party's over stays open to a full link.

Note (2026-12-22, last reading): The places, as of the last reading: crates/lumap-control/src/web/phones/http.rs, handle_phones_admin, the arms ("POST", "/api/phones/deny") (lines 160 to 163) and ("POST", "/api/phones/remove") (lines 164 to 171); may_let_in is at line 116. What a person sees today. Removed: the owner's phone shows 'This phone was removed. Somebody removed it in lumap, or ended the party. To come back, ask for a new code and scan it.', and it is gone from Known phones on the computer with no word there of who did it. Denied: the waiting phone shows 'The computer did not let this phone in, or nobody pressed Allow within 10 minutes. Ask the owner for a new link.', and its row goes from Waiting to join though nobody pressed Deny. Why deny matters still, now that a bare token cannot read the digits: a program that also has the invitation's code can hold 15 requests with 15 different pairs of digits under the real phone's name and deny the real one, so 15 times in 100 one of them matches what the person compares.
