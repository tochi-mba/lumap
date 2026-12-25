---
id: companion-set-up-for-anyone
title: Companion: set one up in a minute by picking a friend, or go as deep as you like
status: open
priority: 1
area: companion
files: []
depends: []
added: 2026-12-22
---
Owner 2026-12-22: 'can the companion make something as well? ... do we have the system in place for devs to allow their companion? ... I want anyone to be able to set up a companion, from simple users to the god-like developers'. What exists (checked in the code): the companion's API and MCP server with three profiles 'Companion only / Companion and show / Everything' (lumap-app editor/panels/steps/companion_connect.rs), a generated kit with OpenAPI, Python and Node clients (lumap-core companion/sdk.rs build_companion_sdk), rights per asker (companion/rights.rs), avatar rigs from a sprite sheet or layers (companion/rig.rs), docs/developers/companion.md and companion-clients.md. So a developer can already plug in any AI; what is missing is below. One door 'Meet your companion' with steps, plainest first, each optional: 1 Pick a friend - tiles of characters with a face, a name and a voice you can hear; 'Say hello' puts it on the wall. It must work with no key at all (the offline words and voice the app already has), saying honestly 'I can chat properly once I have a brain' with the two ways to give it one. 2 What may it do - plain switches from rights.rs in the person's words (Talk to me, Look through the camera, Change the room's light, Make things, Speak to guests), each off until chosen, with what leaves this computer said beside it. 3 How it behaves - how chatty, quiet hours, bedtime, a name it answers to. 4 Its brain - built-in (a Claude key, cost shown, see copilot-first-use-errors-and-memory and the current model ids in copilot-model-and-photo-consent-are-true), a model on this computer, or 'my own AI'. 5 Its looks - your own picture, a sprite sheet or layers (companion-avatar-and-persona-packs). 6 For developers - the kit (companion-developer-kit-is-complete). UI/UX: the first page has one bright button and nothing technical; 'API', 'MCP', 'endpoint' and 'profile' appear only at step 6; every step can be redone later from the same door; turning the companion off is one press and is remembered (see night-defaults-dim-and-wind-down-ends: 'go away' is forgotten at restart today). Done: a UI test goes from nothing to a companion on the wall in four presses with no key; each right has a test that it is refused while off.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
