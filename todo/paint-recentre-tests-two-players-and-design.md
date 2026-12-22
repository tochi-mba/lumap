---
id: paint-recentre-tests-two-players-and-design
title: Tests for Recentre with two people painting, and for controllers being read in Design
status: open
priority: 3
area: rig
files: [crates/lumap-session/src/state/pad_pointer_state.rs, crates/lumap-app/src/editor/live_gamepad.rs]
depends: []
added: 2026-12-22
---
Found while reviewing paint-recentre-the-controller (2026-12-22), by reading; nothing was run. Two things that change does have no test. (1) Two people draw at once: the Recentre button ends both lines and starts both again in the middle, and a stick pressed in on one controller leaves the other's line whole and unbroken. The tests there use one controller. (2) sync_gamepad reads the controllers in Design when the show has controller paint (paints_with_controller in live_gamepad.rs); take that line out and every test still passes. The choice is a local value in sync_gamepad, so a test needs it as a small function of its own, or a hub that is fed by a test. Done looks like: a test for each that fails without the code it covers. UI/UX: none.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
