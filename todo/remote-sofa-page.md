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
`pause_show`, `resume_show`, `record` (decided, D2: `record` is for the owner's phone link only, never a Room or Guest link, and `/do/record` over OSC from the network is refused; keys-that-act-in-a-live-show states the rule). Generate the OSC addresses `/do/<command>` from the same
list, which also gives MIDI all of it. Files:
`crates/lumap-core/src/command/{mod,meta,catalog}.rs`, `state/command_bus.rs`,
`web/{routes,roles,wire}.rs`, `assets/remote.*`, and a page test in `tests/remote/`. Needs:
`remote-taps-land-and-say-so` (done). Risk and fallback: a guest opening projector windows: the role
table refuses, with one test per role and command. Anything that would end a running show asks
"Stop the show first?" on the phone. Done when: a test walks every command marked for the phone
and finds it in the menu of the role that may run it; from the phone Light Chase starts and stops.
Size: medium. Value 5. Sure 5.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `CommandMeta` is in
`crates/lumap-core/src/command/mod.rs` (162) with the titles in `command/meta.rs` ("Identify
projectors" 89, "Hold wall" / "Resume live wall" 102, "Push to wall" 115); it has no
`phone_roles` field yet. No `/api/command` route exists (grep finds none). The page's tabs
today are Show, Room, Companion, Game and Ask (`crates/lumap-control/assets/remote.html`), with
`remote-home.js` and `tests/remote/home.test.mjs` already there: read them first, "Home" may be
partly built.

UI/UX additions to the plan:
- Home is the first tab for Full, Show and Room phones. Top: one line of what is on now ("On
  the wall: Fireplace. Music: paused."). Then large buttons, at least 48 px high, two across:
  Tonight, Atmospheres, Games, Music, Lamp, and last, apart from the others, "Wall off".
- A button that cannot run now is greyed and says why under its title, in the editor's own
  words ("Needs a scan", "A show is running").
- "Wall off" is blackout: one tap, and the same button then reads "Wall on". It always works,
  also when everything else is greyed.
- Anything that would end a running show asks first: "Stop the show first?" with "Stop and
  start <name>" and "Keep the show". Nothing else asks.
- After a tap the button shows "Starting..." and then the status line changes; if lumap says
  no, the reason is shown in place ("That did not start: no controller is connected").
- A Guest sees Home only with what the owner allows (a game, when the owner has allowed guests to play).
- `open_show` lists recent shows by name and number, never a path, and never one that is
  missing its file.
- For an expert: every command is also `/do/<command>` in OSC and so in MIDI; list them in
  `docs/reference/osc.md` from the same table, with a test that the page and the doc agree.
- Every button has an `aria-label` that is its title plus its state; no state by colour alone.
- Until this is done the two CHANGELOG lines the task names are wrong: correct them in the
  first change.
- Guide: `docs/interactive/phone-remote.md`; CHANGELOG.

Done looks like, by the real way in: the task's walk over every phone-marked command, one test
per role and command that a refused one answers 403 with a reason, a page test in
`tests/remote/` that taps Games then Light Chase and sees the POST and the new status, and an
OSC test that `/do/<command>` runs the same command.

Split when taken: 1. `phone_roles`, `POST /api/command` and the role table with its tests
(reviewed by someone who did not write it); 2. the `menu` block in the wire state and the Home
tab; 3. the missing commands (`open_show`, `play_playlist`, `next_song`, `pause_show`,
`resume_show`, `record`); 4. `/do/<command>` in OSC and the reference page.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-remote-sofa-page.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D2 decided: a recording starts only from a person at this computer or on the owner's phone link. The `record` command stays for the owner's link only; Room and Guest links and network OSC are refused. Audit C22: the page has a Room tab today (remote-home.js); the body already says to read it first.
