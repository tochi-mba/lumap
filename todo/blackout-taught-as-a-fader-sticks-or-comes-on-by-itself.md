---
id: blackout-taught-as-a-fader-sticks-or-comes-on-by-itself
title: Blackout cannot be taught to the camera as a fader
status: open
priority: 1
area: vision
files: [crates/lumap-app/src/editor/panels/steps/camera_learn.rs, crates/lumap-app/src/editor/panels/param_menu.rs, crates/lumap-core/src/cammap.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the second reader of blackout-held-by-a-sign-sticks-if-let-go-while-teaching, by reading, not run. The Camera card offers Blackout in 'What it does' and 'Learn as fader' beside it, so it is two clicks away. A fader sends the reading as a number, and a yes-or-no value takes any number but 0 as on (ParamValue::as_bool). So a zone reading of 0.01, which is noise, turns Blackout on by itself; the last small step down to 0 (1/256 or less) is not sent, so Blackout sticks; and while something is taught no fader moves, so letting go then sticks it too. Done looks like: 'Learn as fader' is greyed out for Blackout with a plain reason, as the three buttons are for a recording; a show file that has such a tie is read as a switch, on at 0.5 and off when let go, without changing the file; check the same for a MIDI fader on Blackout. Tests: the card does not offer it; a tie of that kind at 0.01 leaves the wall lit, at 1.0 blacks it, at 0 lifts it, also while something is taught. Never written-first: build it, and a second reader.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
