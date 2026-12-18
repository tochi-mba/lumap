---
id: controller-speaker-rig-check
title: Rig check: game sounds on the real controller's speaker over USB
status: open
priority: 3
area: game
files: [crates/lumap-sources/src/game_sfx.rs, crates/lumap-sources/src/audio/player.rs, crates/lumap-sources/src/live_input/os.rs]
depends: []
added: 2026-12-14
---

On the real rig, plug the pad in by USB, choose Game sounds: Controller (USB only) in the Game Mode card, play Room Breaker and Light Chase, and check: the note names the pad's speaker; the effects come out of the pad, not the room; latency is short enough to feel tied to the hit (ffplay starts a process per effect); over Bluetooth the note says none was found and the room plays them. If the Windows endpoint name of this pad is not matched by controller_speaker (it looks for 'Wireless Controller' or 'DualSense'), add its name and a test. Done: a note of what was heard on the task, and any fix.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-controller-speaker-rig-check.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
