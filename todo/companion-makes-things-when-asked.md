---
id: companion-makes-things-when-asked
title: Companion: 'make it snow in here' - it makes a look, an effect or a mask and shows it before it is kept
status: open
priority: 2
area: companion
files: []
depends: [make-from-blocks, made-things-eyes-speed-and-reach]
added: 2026-12-22
---
Owner 2026-12-22: 'can the companion make something as well? ... do we have the system in place for devs to allow their companion? ... I want anyone to be able to set up a companion, from simple users to the god-like developers'. What exists (checked in the code): the companion's API and MCP server with three profiles 'Companion only / Companion and show / Everything' (lumap-app editor/panels/steps/companion_connect.rs), a generated kit with OpenAPI, Python and Node clients (lumap-core companion/sdk.rs build_companion_sdk), rights per asker (companion/rights.rs), avatar rigs from a sprite sheet or layers (companion/rig.rs), docs/developers/companion.md and companion-clients.md. So a developer can already plug in any AI; what is missing is below. The companion cannot make anything today; it moves, speaks, shows cards and, with a wider profile, runs commands. Wanted: a right 'Make things' (off by default, its own switch, in rights.rs beside the others) and one tool `make` on the API and MCP that takes a recipe in the shared form of make-your-own-one-door (never raw code, except a shader when the owner ticked 'May write shaders') and returns what it looks like. Spoken or typed: 'make it snow', 'a mask like a fox', 'something calm for bed'. It appears on the wall as a try, with the companion saying what it made and 'Keep it?'; nothing is added to the Library or a live show without a yes from a person in the room (the owner's phone, the laptop, or a spoken yes when the owner allowed voice). Any AI a developer connects gets the same tool with the same limits, so their companion can make things too. UI/UX: in the companion's card one switch 'May make looks and effects for me', with the cost said for the built-in AI; a made thing is marked with the companion's face in 'Mine'; 'Undo what the companion made' is one press. During a live show it only suggests. Done: a test asks through MCP with the Companion-only profile and is refused with words, with the right on gets a valid recipe drawn as a try, and an invalid or unsafe recipe is refused and never drawn.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: make-by-saying-it now states the same exception to 'never raw code' (a shader when the owner ticked 'May write shaders').
