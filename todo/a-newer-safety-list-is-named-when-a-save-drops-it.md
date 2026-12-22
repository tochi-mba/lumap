---
id: a-newer-safety-list-is-named-when-a-save-drops-it
title: A safety list this lumap cannot read is named before a save drops it
status: open
priority: 3
area: session
files: [crates/lumap-core/src/private_parts.rs, crates/lumap-core/src/project/unknown.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the reader of the test fixers' changes, by reading, not run. The list of safety sources in a show's Focus settings belongs to this computer, so a save leaves it out of the file and the check for 'parts a save would lose' (project/unknown.rs parts_lost) no longer names it. Right for a list of names. But if a newer lumap ever writes something else under that key (a list of tables, say), this lumap keeps only the entries that are plain names and the rest vanish from the file unreported and unasked, which is exactly what parts_lost exists to prevent. Done looks like: parts_lost leaves the key out only when it is a list of strings; anything else under it is named like any other unknown part; one test with a list of numbers under focus.safety_sources sees it named; the existing test what_a_save_keeps_on_this_computer_is_not_named still passes. No UI.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
