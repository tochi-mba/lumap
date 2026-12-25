---
id: companion-avatar-and-persona-packs
title: Companion: make its looks and character yourself, and send it to a friend as one file
status: open
priority: 3
area: companion
files: []
depends: [companion-set-up-for-anyone, app-share-and-install]
added: 2026-12-22
---
Owner 2026-12-22: 'can the companion make something as well? ... do we have the system in place for devs to allow their companion? ... I want anyone to be able to set up a companion, from simple users to the god-like developers'. What exists (checked in the code): the companion's API and MCP server with three profiles 'Companion only / Companion and show / Everything' (lumap-app editor/panels/steps/companion_connect.rs), a generated kit with OpenAPI, Python and Node clients (lumap-core companion/sdk.rs build_companion_sdk), rights per asker (companion/rights.rs), avatar rigs from a sprite sheet or layers (companion/rig.rs), docs/developers/companion.md and companion-clients.md. So a developer can already plug in any AI; what is missing is below. A companion is a face, a voice, a way of talking and what it may do. Looks, plainest first: pick a tile; one picture (it bobs and blinks by being squashed a little); a picture with a second 'mouth open' and 'eyes shut' (the layered rig, rig.rs LayeredRig); a sprite sheet (SpriteSheetRig) with moods; a face that copies the owner's own (face-a-character-copies-you). Character: a few sliders (cheeky to calm, talkative to quiet), a paragraph in the owner's words, or a prompt file for the developer. A pack is one file with all of it except the rights and any key, opened the way app-share-and-install opens anything: it shows what it is and asks; rights always start off on the computer that receives it. UI/UX: the maker shows the companion on a drawn wall talking while you change it; a picture that will be hard to see on a wall (dark, thin lines) says so. Done: each kind of looks has a test, a pack round-trips, a received pack cannot switch a right on.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
