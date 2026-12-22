---
id: controller-speaker-rig-check
title: Rig check: game sounds on the real controller's speaker over USB
status: open
priority: 3
area: game
files: [crates/lumap-sources/src/game_sfx.rs, crates/lumap-sources/src/audio/player.rs, crates/lumap-sources/src/live_input/os.rs, crates/lumap-app/src/editor/panels/steps/game.rs]
depends: []
added: 2026-12-14
---

On the real rig, plug the pad in by USB, choose Game sounds: Controller (USB only) in the Game Mode card, play Room Breaker and Light Chase, and check: the note names the pad's speaker; the effects come out of the pad, not the room; latency is short enough to feel tied to the hit (ffplay starts a process per effect); over Bluetooth the note says none was found and the room plays them. If the Windows endpoint name of this pad is not matched by controller_speaker (it looks for 'Wireless Controller' or 'DualSense'), add its name and a test. Done: a note of what was heard on the task, and any fix.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `controller_speaker` is in
`crates/lumap-sources/src/audio/player.rs` (about line 270); the choice "Controller (USB
only)" and "Room speakers" is in `crates/lumap-sources/src/game_sfx.rs` (about lines 419
and 923); the Game Mode card is `crates/lumap-app/src/editor/panels/steps/game.rs`.

This needs the real controller, a USB cable and ears. An agent writes the try-out card;
the owner or somebody in the room does it. There is no card for it in `tryout/` yet.

Done looks like:
- `tryout/controller-speaker-rig-check.md` with the steps above one by one and a line to
  fill in for each: what the note on the card said, where the sound came from, whether the
  hit and the sound felt like one event (and a rough delay if not), what happened over
  Bluetooth.
- The Windows name of the pad's speaker, as Windows lists it, written into this task. If
  `controller_speaker` does not match it: the name added and a unit test with that exact
  string.
- If the delay is too long to feel tied to the hit, a new task ("game sounds without a
  process per effect"), not a fix squeezed in here.

UI/UX to check while there, and write down:
- Does the note on the Game Mode card say in plain words where the sound will come from
  ("Sounds play from the controller's speaker") and, over Bluetooth, why not and what to
  do ("The controller's speaker works with a USB cable only. Plug it in, or keep the room
  speakers.")?
- Unplugging the cable mid-game: do the sounds move to the room by themselves, with one
  line saying so, and no silence?
- Is the choice reachable by keyboard and named for a screen reader?

Docs: `docs/interactive/game-mode.md` only if the words change; no ADR is needed for a
rig check (the Docs list below asks for one: ignore it unless a design decision is made).

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-controller-speaker-rig-check.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
