---
id: installer-double-click-and-running-show
title: Installer: a double-click opens a show, and it asks before closing a running lumap
status: open
priority: 2
area: release
files: []
depends: []
added: 2026-12-22
---
Written 2026-12-22, and nothing of it run on Windows: docs/plans/untested/installer-double-click-and-running-show.md says what was written, the commands that prove it and what to check by hand. Done in the app and tested there: lumap tells the installer whether a show is live, and the portable copy points to the new zip instead of installing a second lumap.

**What is left:** run that page on Windows (CI's Windows job runs the scripts), press the dialogs by hand, fix what it finds, have someone who did not write it review the installer and the deleting, then delete that page and this task.

**The way chosen for the double-click:** shows keep the name `.lumap.toml`, so Windows sees `.toml`. With the task ticked, the installer gives `.toml` to lumap only when nothing else on the computer opens it; an editor already chosen stays, and uninstalling gives it back. Shows people already have need no change. No start-up code changed: a show given on the command line opens already, and goes to the lumap that is open. A show file ending of its own (`.lumap`) would also work beside an editor; it touches the open and save boxes, dropping files, the hand-over and every guide, so it is a task of its own if wanted.

**Not changed, on purpose:** updates downloading unasked by default (update/flow.rs) is the owner's decision.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
