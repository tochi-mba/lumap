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
Found 2026-12-22 by the second reader of playlist-keeps-live-changes-when-the-folder-fails, by reading, not run. When neither the show's folder nor lumap's own takes what was changed live in a show that has left the wall, the notice says so and closing waits once, but the only ways out it names are to bring the folder back or make room: the show is not the open one, so Save As does not reach it, and closing again loses it. Done looks like: that notice has one button, Save a copy elsewhere..., which writes each show named there (Left.file) as a show under the folder the person picks, never over a file that is there, and the notice goes once they are written; the second close still closes. Also: twenty rounds of one show that each differ in something no file explains (a surface moved from a controller, a show that left the wall in the middle of a fade) fill the 20 names of safety-copies in one evening, and what comes after is kept nowhere: say it at the first that is refused once the show is over, and DECIDED (lead, 2026-12-22): a later round may write over that evening's earlier copy of the same show when it holds everything the earlier one did. By reading that is so, and done already, only for a round nobody edited (go_on_from takes over its copy). A round with something set by hand is NOT held by the next, which starts from the file with only the projector settings, ambient scene and rules put in: writing over that copy would lose it, so it stays, unless the two are first shown to hold the same. Never delete a copy to make room without asking. A UI test presses the button and reads the file back. Read by someone who did not write it.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, last-reader-a023): Last reading 2026-12-22, by reading: each round in which a hand sets Master, Blackout or a level no cue stores takes a safety copy name of its own (state/left_shows.rs leave_the_wall), so a playlist all night on a dead folder reaches 20 sooner. From then on only the log says so (keep_unsaved in state/session.rs); the person is told when the session ends (say_left). No copy is deleted.
