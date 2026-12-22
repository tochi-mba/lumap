---
id: held-hour-changes-are-never-a-flash
title: A held hour that is changed fast never flashes the wall
status: open
priority: 1
area: lab
files: [crates/lumap-session/src/state/mod.rs]
depends: []
added: 2026-12-22
---
Found by the third reading of look-midnight-over-the-shelf (2026-12-22, read not run). A look that knows the hour (Midnight over the shelf, the tree that knows the date, clocks) cuts to a new picture each time the held hour changes. The lab's `hour` action can change it many times a second: swept from 23:00 to 24:00 in two seconds, Midnight makes up to seven cuts, each lifting up to about 17 % of the picture by a tenth, which is more than three rises a second (decision D7). There is no slider for it, only the lab.

Wanted: the guard lives in one place for every look that knows the hour (find the editor's hold-the-hour edit by grep for `hold_hour`; the file named above is a guess). A new held hour is taken at most once a second, the last one asked for always wins in the end, and the answer to the caller says when it was held back. No look carries its own guard.

Done when: a test drives the lab's real `hour` action twenty times in one second against a project with Midnight over the shelf on a surface, and counts at most three rises of a tenth in any place in any second; and the last hour asked for is the one shown two seconds later. Dangerous kind (light on people): second reading and a real run before it lands.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
