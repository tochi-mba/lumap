---
id: blackout-a-person-pressed-is-never-ended-by-a-sign
title: A Blackout a person pressed is never ended by a hand sign or a zone
status: open
priority: 1
area: vision
files: [crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/live_hands.rs, crates/lumap-core/src/cammap.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the second reader of blackout-held-by-a-sign-sticks-if-let-go-while-teaching, by reading, not run. A sign or zone tied to /show/blackout as a switch sends 'off' whenever its reading falls below 0.5, whoever turned Blackout on. So Blackout ends, though a person pressed it and did not press again, when: B was pressed first and a sign is then made and dropped; a sign holds it, the person presses B off and on again, and drops the sign; the camera stops, hands are switched off or Try your hands opens after either of these. Also: with two signs tied to it, letting go of one ends it while the other is still made (a fist opened into an open hand can do it in one picture); a zone reading that dips from 0.5 to 0.45 ends it although a press counts as let go only at RELEASE_AT (0.35); and after B lifted it, a camera that stops and comes back with the hand still up turns it on again with no new sign. The fixed rule: Blackout may stay on longer than needed; only the sign that turned it on, truly let go, or a person's press may end it; it never comes on by itself. Done looks like: the app remembers which signs and zones hold the Blackout (one joins only when it turns it on, or joins others that already hold it), forgets them as soon as Blackout is seen off, and sends 'off' only when the last of them is let go; a press off and on between two camera reports is seen too (count the presses, do not only compare the value); a hand that is still up when the camera comes back is not a new sign. Tests through camera_events and the real B key for each case above, while something is taught and not. Never written-first: build it, and a second reader.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
