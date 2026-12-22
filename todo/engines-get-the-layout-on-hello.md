---
id: engines-get-the-layout-on-hello
title: An engine that says hello gets the layout again
status: later
priority: 3
area: game
files: [crates/lumap-app/src/editor/live_camera_osc.rs, crates/lumap-session/src/state/game_osc.rs]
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

## Read before taking (2026-12-22): not written, the text above is wrong in places

Read from the code, not run. No code was written.

What is false above:

- The hello goes the other way. lumap sends `/lumap/hello` to the game once a second
  (`tell_game` in `state/game_osc.rs`); the kit's scripts answer each one with `/game/hello`.
  lumap has no handler for a `/lumap/hello` that comes in.
- `stage_kit/` only writes files. `/lumap/stage/layout` is sent by `emit_layout_if_changed` in
  `crates/lumap-app/src/editor/live_camera_osc.rs`, called from `stream_game_vision_impl`, and
  only while Game Mode and `stream_vision` are on.
- That message is not where the surfaces are. It is 11 numbers (`stage_layout_osc_args` in
  `lumap-core/src/game/spatial_audio.rs`): how many surfaces, canvas size, playable bounds, door,
  ledges, more than one surface, speaker channels. Corners are only in `stage.json`.
- No script in the Unity, Godot or TouchDesigner starters reads `/lumap/stage/layout`. The Unity
  and Godot ones read `stage.json` when they start and again when the file changes, so a restarted
  game has the wrong places only when that file is old (*Auto-sync stage.json* off).
- "To that engine" and "an address that is not allowed" do not exist. `OscServer` throws the
  sender's address away before a message reaches the editor, and lumap sends to one address, the
  show's `osc_host` and `osc_port`. Answering a sender would change who lumap talks to.

What is true: `/lumap/stage/layout` goes out once per change over UDP, so a game of one's own that
listens for it and starts later misses it. A changed `osc_host` or `osc_port` does not send it
again either (`last_layout_sig` is not cleared).

Why not "answer each `/game/hello`": it comes every second from every running game, so it does not
mean "I just started", and it is a message from the network that would make lumap send.

Suggested instead: send the layout again beside lumap's own `/lumap/hello`, once a second, to the
address already allowed (`game_messages_may_go`). Nothing that comes in sets it off, so nobody can
make lumap send more, and a restart or a new address is right within a second. It needs the two
files in `files:` above. To decide first: whether a layout of 11 numbers is worth it before a kit
script reads it, or whether sending the corners (a new message) is what is really wanted.

Tests that would prove it: with a made-up game on a UDP socket, the same layout comes again after
a second with nothing changed; many `/game/hello` in one second bring no more than one; with Game
Mode off, or an address nobody said yes to, nothing is sent. Docs: `docs/developers/game-kit.md`
says when it is sent, and `/lumap/stage/layout` is missing from `docs/reference/osc.md` (made from
`panels/steps/osc_addresses.rs`).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, crew-four): Read against the code by crew four: the premise is false. lumap sends /lumap/hello once a second and the engine answers /game/hello (state/game_osc.rs tell_game); no layout goes over OSC at all, only the file stage.json, which both starters read at start and reload when it changes. So an engine started late already has the layout, unless auto-sync is off or it reads another copy (another computer). What is really missing: (1) a layout over the network for an engine on another computer, which is a new message to a network peer and must be built, tested and security-read, not written first; (2) tell_game sends a seat's here and colour only when the seat is new, so an engine restarted mid-evening is not told who is seated until a controller reconnects. Rewrite or close.
