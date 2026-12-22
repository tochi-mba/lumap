---
id: engines-get-the-layout-on-hello
title: An engine that says hello gets the layout again
status: later
priority: 3
area: game
files: [crates/lumap-session/src/stage_kit/mod.rs]
depends: []
added: 2026-12-22
---
An engine started after lumap does not know the surfaces until something changes. Send the layout when it says hello.

Added 2026-12-22 (to-do review).

What is wanted, in full: a game engine (Unity, Godot, TouchDesigner) learns where the
surfaces are from lumap. lumap sends the layout when it changes. An engine started after
lumap, or restarted in the middle of an evening, gets nothing until someone moves a corner,
so its game is drawn in the wrong place. The engine already announces itself with
`/lumap/hello`; lumap should answer that by sending the whole layout again to that engine.

Where it lives: `crates/lumap-session/src/stage_kit/mod.rs` (the kit's scripts and their test list `/lumap/hello`
among the addresses "the scripts listen for"); who sends and receives it at run time was not
found by this review beyond that file: grep for `/lumap/hello` in `crates/lumap-session/src`
and `crates/lumap-control/src` (the OSC server) first. The starter scripts are
`examples/unity-starter/` and `examples/godot-starter/`.

Done looks like: a test starts the OSC side, sends `/lumap/hello` from a made-up engine on a
socket and receives the layout messages without anything in the show changing; a second
hello within a second is answered once (no flood); a hello from an address that is not
allowed is ignored as today.

No UI in lumap: nothing a person sees changes, except that a restarted game is in the right
place. For the developer: `docs/developers/game-kit.md` and `docs/reference/osc.md` (made
from code, "What lumap sends to a game") say that hello is answered with the layout; a
`CHANGELOG.md` line.

Size: one change.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, crew-four): Read against the code by crew four: the premise is false. lumap sends /lumap/hello once a second and the engine answers /game/hello (state/game_osc.rs tell_game); no layout goes over OSC at all, only the file stage.json, which both starters read at start and reload when it changes. So an engine started late already has the layout, unless auto-sync is off or it reads another copy (another computer). What is really missing: (1) a layout over the network for an engine on another computer, which is a new message to a network peer and must be built, tested and security-read, not written first; (2) tell_game sends a seat's here and colour only when the seat is new, so an engine restarted mid-evening is not told who is seated until a controller reconnects. Rewrite or close.
