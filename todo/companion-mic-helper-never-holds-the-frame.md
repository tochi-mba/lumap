---
id: companion-mic-helper-never-holds-the-frame
title: The companion's microphone helper can never hold the picture
status: open
priority: 1
area: companion
files: [crates/lumap-session/src/state/companion_mic.rs, crates/lumap-app/src/editor/frame.rs]
depends: [freeze-after-telling-the-companion]
added: 2026-12-22
---
Found 2026-12-22 by reading, not run, while looking for the cause of freeze-after-telling-the-companion. poll_companion_mic runs on the frame path (lumap-app/src/editor/frame.rs) and, in lumap-session/src/state/companion_mic.rs, writes a control line to the lumap-ears helper's stdin whenever the companion starts or stops speaking, and waits for the helper to end after killing it. A write to a pipe blocks when the helper has stopped reading and the pipe is full; a wait blocks when Windows cannot end the process. Either holds the editor and every projector window still for as long as it lasts, in a live show too. Every other helper lumap talks to was moved off the frame thread for this reason (speech: its own thread and a time limit; the controller helper: try_send; the spoken clip: threads). Done looks like: the helper is spoken to from its own thread through a queue that never blocks the frame (a full queue drops the oldest control line and says so in the log); a helper that does not take a line within a time limit, or does not end when asked, is given up on and the status line says in plain words that the microphone stopped listening and how to turn it on again; nothing on the frame path waits on a child process; a test puts a fake helper that never reads in place of the real one (the neighbours' tests for the speech helper show how) and sees frames keep coming and the plain line appear. It needs the microphone on and the helper present to matter: say in the guide what the person sees. The companion's session side is held by the fourth crew: whoever takes this tells them first. UI/UX: one calm line in the status bar, never a dialog over a live show; the two REX colours only.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, w4/companion-mic-helper-never-holds-the-frame): Written 2026-12-22, not built or run: see docs/plans/untested/companion-mic-helper-never-holds-the-frame.md
