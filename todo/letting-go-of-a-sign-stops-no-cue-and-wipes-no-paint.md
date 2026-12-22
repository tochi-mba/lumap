---
id: letting-go-of-a-sign-stops-no-cue-and-wipes-no-paint
title: Letting go of a sign held as a switch does not stop the cues, wipe paint or end a recording
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/state/control.rs, crates/lumap-core/src/camlearn.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the second reader of blackout-held-by-a-sign-sticks-if-let-go-while-teaching, by reading, not run. Editor::dispatch_control ignores 'off' for GO, Back, Pause and Resume, but /cue/stop and /paint/<id>/clear do their work on 'off' as well. A sign tied to one of them as a switch stops the cues, or wipes the paint, once when made and once more when let go, even if somebody started the cues or painted meanwhile. And /record/active cannot be taught on the card, but a show file may hold such a tie: made, the sign starts a recording, let go, it ends the one a person started; owner decision D2 says a recording never follows a hand sign (hands-off-switch-while-live has the rules part of this, not the Camera learn ties). Done looks like: both commands ignore 'off' as GO does, from OSC and MIDI too; the camera map never sends to /record/; tests for each through handle_control and camera_events.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
