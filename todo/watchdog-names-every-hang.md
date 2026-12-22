---
id: watchdog-names-every-hang
title: The watchdog names every hang, also one between frames and one in a helper's thread
status: open
priority: 2
area: app
files: [crates/lumap-session/src/watchdog.rs, crates/lumap-app/src/editor/frame.rs]
depends: [freeze-after-telling-the-companion]
added: 2026-12-22
---
Found 2026-12-22 by reading, not run, while looking for the cause of freeze-after-telling-the-companion. Three gaps in what lumap writes when it stands still. (a) It restarts itself only after 20 s and only in a live show (or when started with the restart-on-stall option): a freeze while editing is logged but lumap stays frozen until the person ends it; decide whether to offer 'lumap stood still: restart it?' through the small helper process outside a show, never by itself when there are unsaved edits it cannot keep. (b) A hang BETWEEN the event loop's callbacks has no part name, so neither the 2 s line nor the 5 s line is written; the only sign is heartbeat lines with no frames and an empty part, thinning to one in ten, which reads like an idle app. Done: a hang with no part is written as 'lumap stood still between frames' with how long, as loudly as any other. (c) The 'other threads' list names only the camera reader, content, recorder, heartbeat and log writer; the voice, microphone, Co-Pilot and sound mixer threads never appear, though they are the ones that talk to helper processes. Done: each long-lived thread reports where it is, the same way. Tests: a fake frame loop that stalls between callbacks gets the new line; a fake helper thread that stalls is named. Nothing here may itself wait on the frame thread or write to disk from it. UI/UX: the line a person reads after a freeze (lumap logs, and the notice at the next start) says in plain words what lumap was doing and for how long, not thread names.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
