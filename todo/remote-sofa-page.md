---
id: remote-sofa-page
title: The sofa page: start games, atmospheres, shows and music from the phone
status: open
priority: 2
area: remote
files: [crates/lumap-core/src/command/meta.rs, crates/lumap-core/src/command/mod.rs, crates/lumap-core/src/command/catalog.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-control/src/web/roles.rs, crates/lumap-control/src/web/wire.rs]
depends: []
added: 2026-12-15
---

What is wrong: **The phone is promised things it has no way to do.** Seen in code.
`command/meta.rs` marks *Identify*, *Hold wall*, *Push to wall*, *Play Room Breaker*, *Play a room
game*, *Stop* and *Game Mode* as open to the phone (97, 110, 123, 216-258), and `CHANGELOG.md:63`
says Light Chase can be picked from the phone remote and `:213` that an atmosphere is open to the
phone and OSC. No phone route, page or OSC address leads to any of them: the only code that builds
a command for the bus is the MCP door. *Fix*: this task; until then, correct the two changelog
lines.

The plan: The sofa page: start anything from the phone.

What: a first tab called **Home** with what is on now and large buttons for what can be on:
*Tonight* (the open show's scenes), *Atmospheres*, *Games*, *Music*, *Lamp*, and *Wall off*. Why
the user would notice: they never walk back to the laptop to start a game or change the mood. How:
one route, `POST /api/command {cmd, ...}`, that takes a command from the command list and is
allowed when the role may run it: add `phone_roles` to `CommandMeta` (Guest: play a game when the
owner allows; Room: atmospheres, hold wall; Show: go live, identify, windows). The state gets a
`menu` block built by the editor: each entry has a title, the command to send, whether it is on,
whether it can run now, and if not the reason. So a new game or atmosphere appears on the phone
with no page change. Add the missing commands that are only lab actions or buttons today:
`open_show` (from recent shows only, by number, never a path), `play_playlist`, `next_song`,
`pause_show`, `resume_show`, `record`. Generate the OSC addresses `/do/<command>` from the same
list, which also gives MIDI all of it. Files:
`crates/lumap-core/src/command/{mod,meta,catalog}.rs`, `state/command_bus.rs`,
`web/{routes,roles,wire}.rs`, `assets/remote.*`, and a page test in `tests/remote/`. Needs:
`remote-taps-land-and-say-so`. Risk and fallback: a guest opening projector windows: the role
table refuses, with one test per role and command. Anything that would end a running show asks
"Stop the show first?" on the phone. Done when: a test walks every command marked for the phone
and finds it in the menu of the role that may run it; from the phone Light Chase starts and stops.
Size: medium. Value 5. Sure 5.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-remote-sofa-page.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
