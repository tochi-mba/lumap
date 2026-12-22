---
id: every-recording-start-says-who-asked
title: Every start of a recording passes one place that knows who asked
status: open
priority: 2
area: security
files: [crates/lumap-session/src/state/control.rs, crates/lumap-session/src/state/mod.rs, crates/lumap-app/src/editor/record/app.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-control/src/web/types.rs]
depends: [a-recording-starts-only-from-a-person]
added: 2026-12-22
---
Found by reading, nothing run. The refusal of a recording asked for by a program is in four places: the command bus, OSC's queue, the phone remote's server and the wall button's action. Editor::record_ask is a public field that panels and the lab write themselves, and Camera learn reaches it through handle_control, round the command bus, with no check. A door added tomorrow is open until somebody remembers. Wanted: the field is private and set by one method that takes who asked (a phone says whether it joined), which refuses a start by anything not marked a person's and never refuses a stop. Done: the four checks are that one, each door has its test, and a new door does not compile without saying who asks.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, every-recording-start-says-who-asked): Written 2026-12-22, not built or run: see docs/plans/untested/every-recording-start-says-who-asked.md

Note (2026-12-22, worktree-agent-a50d67e53d311bdd2): The notice that a show is not being filmed says Error on its pill, which it is not: PanelState.error, the one notice that stays, has no other kind (error_toast in panels/shell_chrome.rs). Give it a note's kind, with an icon and no third colour.

Note (2026-12-22, worktree-agent-a50d67e53d311bdd2): In a live show, R pressed while a recording is being finished says 'press R again to stop recording' (record_key in editor/record/app.rs). With nothing queued it does nothing more; with a recording queued behind that one, the second press drops the queued one (record_ask, Stop while Finishing). It should say that the last recording is still being finished, and keep the queued one.

Note (2026-12-22, last reading of the mend): A recording queued with Start while the last one is being finished keeps back the notice that a show is not filmed (films_or_will in editor/record/show.rs). If that queued one is then refused because the camera or ffmpeg has gone (start_next_recording), only the status line says 'Cannot record', and the show goes on unfilmed with no lasting notice.
