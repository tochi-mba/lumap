---
id: one-door-for-assistants
title: One door for assistants: ten tools with pictures in place of two doors and a 700-line skill
status: open
priority: 3
area: lab
files: [crates/lumap-control/src/mcp.rs, crates/lumap-control/src/mcp_tools.rs, crates/lumap-control/src/lab/server.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-app/src/editor/panels/steps/companion_connect.rs]
depends: [make-my-room-a-show, errors-say-the-next-step]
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

## Added 2026-12-22 (todo review: where it lives, UI/UX, done, split; read from the code, not run)

As the code stands. MCP is `crates/lumap-control/src/mcp.rs` and `mcp_tools.rs` with the
profiles `show` and `studio` (`McpProfile`), started from `crates/lumap-app/src/cli.rs`; the
lab's server is `crates/lumap-control/src/lab/server.rs`; the bus is
`crates/lumap-session/src/state/command_bus.rs`; the Lab pill ("Lab", "Lab working", "Lab
paused") is `crates/lumap-app/src/editor/panels/lab_pill.rs`. The switch's words "Let an
assistant on this computer work in lumap" are not in the code. `make_room_show` is not built
(`make-my-room-a-show`).

UI/UX.
- Where: the place where the companion and assistants are connected
  (`crates/lumap-app/src/editor/panels/steps/companion_connect.rs`). One switch, "Let an
  assistant on this computer work in lumap", off at first, with two lines under it: what it
  can do ("It can scan, map, design and run your show") and what it cannot ("It cannot be
  reached from the network."). What it must ask the owner for first (deleting, spending,
  the real projector) is the owner's to decide; write the answer here before building.
- Turning it on shows the one line to give the assistant (`lumap mcp --lab`) with "Copy".
- While an assistant works, the Lab pill in the top bar shows who and what ("Lab working:
  scanning"), with "Pause". Pause stops it at once; say so on hover.
- Failures reach the assistant as error results with a next step (`errors-say-the-next-step`),
  and the person sees the same sentence in the pill's list.
- During a show: only what the command list marks as allowed live; the rest is refused with
  a sentence. Whether an assistant may end a blackout is for the owner to decide; until then
  it may not.
- The switch, "Copy" and "Pause" have spoken names; working and paused are words, not a
  colour alone.
- Phone remote: nothing; the network door keeps the companion and show tools only.
- Words to update: `docs/developers/mcp.md`, `docs/developers/lab.md`,
  `docs/interactive/co-pilot.md`, `docs/developers/companion.md`, `CHANGELOG.md`.

This changes what an outside AI may do, so it gets a reviewer who did not write it, and the
token file stays.

Done looks like: the test client with no skill text that makes a mapped surface with content
in the fake room in under fifteen calls, over the real MCP door; a test that the door is
closed with the switch off and is not reachable from another address; a UI test flips the
switch and presses "Pause" while a fake client works; the twelve tasks counted before and
after, with the counts in the hand-back.

Split when taken (the to-do says large).
1. The MCP server in front of the lab's queue on 127.0.0.1, with `look`, `state`, `find`,
   `set` and `undo`, the switch and the pill.
2. `scan`, `map`, `design`, `run_show`, with pictures as image content.
3. `make_room_show`, when `make-my-room-a-show` is in.
4. Lab actions derived from the command list; the twelve tasks.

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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: the pill is described twice: 'Claude is working here' with Pause and End (lab-pause-really-pauses-and-mcp-keys-stay) and 'the Lab pill shows who is at work with Pause' (one-door-for-assistants). One pill; lab-pause-really-pauses-and-mcp-keys-stay owns pause and revoke.
