---
id: show-kept-nowhere-can-be-saved-elsewhere
title: What a playlist changed live and could keep nowhere can be saved to a folder the person picks
status: open
priority: 1
area: session
files: [crates/lumap-session/src/state/left_shows.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the second reader of playlist-keeps-live-changes-when-the-folder-fails, by reading, not run. When neither the show's folder nor lumap's own takes what was changed live in a show that has left the wall, the notice says so and closing waits once, but the only ways out it names are to bring the folder back or make room: the show is not the open one, so Save As does not reach it, and closing again loses it. Done looks like: that notice has one button, Save a copy elsewhere..., which writes each show named there (Left.file) as a show under the folder the person picks, never over a file that is there, and the notice goes once they are written; the second close still closes. Also: twenty rounds of one show that each differ in something no file explains (a surface moved from a controller, a show that left the wall in the middle of a fade) fill the 20 names of safety-copies in one evening, and what comes after is kept nowhere: say it at the first that is refused once the show is over, and decide whether later rounds of one evening may go over an earlier round of the same evening. Never delete a copy to make room without asking. A UI test presses the button and reads the file back. Read by someone who did not write it.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
