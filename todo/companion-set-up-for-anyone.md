---
id: companion-set-up-for-anyone
title: Companion: set one up in a minute by picking a friend, or go as deep as you like
status: open
priority: 1
area: companion
files: [crates/lumap-app/src/editor/panels/steps/companion_meet.rs, crates/lumap-session/src/state/companion_meet.rs]
depends: []
added: 2026-12-22
---
Owner 2026-12-22: 'I want anyone to be able to set up a companion, from simple users to the god-like developers'. Built: the door *Meet your companion* on the AI Companion card (lumap-app editor/panels/steps/companion_meet.rs, lumap-session state/companion_meet.rs) with step 1 (pick a friend, Say hello, no key) and three switches of step 2 (Talk to me out loud, Look through the camera, Change the room's light), each off after a first hello and each with a test that it is refused while off, and two buttons that lead to a brain. Left, plainest first, each optional and in the same door: (a) hear a friend's voice before choosing it; today they all share the computer's one voice (companion-voice-of-its-own). (b) The switch Make things, once the companion can (companion-makes-things-when-asked). (c) The switch Speak to guests: a gate in state/companion_rights.rs for CompanionAsker::GuestPhone that is refused while off, while a guest's 'stop' always works. (d) A switch for listening, with what the microphone keeps said beside it. (e) Step 3, how it behaves: how chatty, quiet hours, bedtime, a name it answers to. (f) Step 4: a model on this computer, and the Claude cost shown in the door. (g) Step 5, its looks: your own picture, a sprite sheet or layers (companion-avatar-and-persona-packs). (h) Step 6, for developers: the kit (companion-developer-kit-is-complete); 'API', 'MCP', 'endpoint' and 'profile' appear only there. (i) The old tick 'Enable AI Companion' still starts a new companion with speech and room changes on; decide whether it should go through the hello. Rules: nothing technical before step 6; every step can be redone; turning it off is one press and is remembered ('go away' is forgotten at restart today, see night-defaults-dim-and-wind-down-ends). Done: every step above is in the door, and each new switch has a test that it is refused while off.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
