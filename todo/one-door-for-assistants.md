---
id: one-door-for-assistants
title: One door for assistants: ten tools with pictures in place of two doors and a 700-line skill
status: open
priority: 3
area: lab
files: [crates/lumap-control/src/mcp.rs, crates/lumap-control/src/mcp_tools.rs, crates/lumap-control/src/lab/server.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-app/src/editor/panels/steps/companion_connect.rs]
depends: [make-my-room-a-show, proof-sheet, errors-say-the-next-step]
added: 2026-12-15
---

The plan: One door for assistants.

What: one MCP server for everything an assistant may do, on this computer: the command list, the
room-show job, the proof sheet and the pictures. The network door keeps the companion and show
tools only. Why the user would notice: one thing to switch on, "Let an assistant on this computer
work in lumap", and any assistant works without the 700-line skill. How: serve MCP in front of the
lab's own queue on 127.0.0.1, started by the assistant with `lumap mcp --lab`. About ten tools,
not two hundred: `look` (wall, camera, proof, editor), `state`, `find`, `make_room_show`, `scan`,
`map`, `design`, `set`, `run_show`, `undo`. Results carry pictures as image content, and failures
as error results. Derive lab actions that have a command from the list, so what is allowed live is
written once. Write twelve test tasks ("put a fire in the box under the TV") and count calls and
errors before and after. Files: `crates/lumap-control/src/{mcp,mcp_tools}.rs`, `lab/server.rs`,
`state/command_bus.rs`, `crates/lumap-app/src/cli*.rs`, `panels/steps/companion_connect.rs`.
Needs: `make-my-room-a-show` to `errors-say-the-next-step`. Risk and fallback: any program on the
computer could ask: the token file stays, off by default, and the Lab pill shows who is at work
with Pause. Done when: a test client with no skill text makes a mapped surface with content in the
fake room in under fifteen calls. Size: large. Value 4. Sure 3.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/lab.md` -- local HTTP /lab routes and automation contracts.
  - `docs/developers/mcp.md` -- MCP tool signatures and descriptions.
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
  - `docs/developers/companion.md` -- companion API/command/rights contract.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-one-door-for-assistants.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
