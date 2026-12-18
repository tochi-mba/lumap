---
id: phones-as-players-and-crowd-voting
title: Phones as players (up to 8 seats), Crowd voting, Cheer pulses, and Game Kit audio
status: untested
priority: 1
area: games
gear: [phone, projector, stereo-or-surround]
session: party-multiplayer
todos: [phones-as-players, game-the-crowd-has-a-say, adaptive-room-game-kit, game-kit-spatial-audio]
added: 2026-12-18
last_tested: ""
---

## Setup

- Connect the projector and speakers, open **Interactive -> Game Mode**, and have 2+ smartphones ready (plus extra browser tabs/phones to test seats-full spectator overflow).
- Optionally open an external Unity/Godot Game Kit sample or run lumap's room simulator / `Check my game` validator.

## Steps to try

1. Start a built-in room game (e.g. *Light Chase*, *Cool Wall*, *Paint the Room*, or *Beat Catch*) and join from Phone 1 and Phone 2 (`POST /api/game/join`); verify assigned seats, player colors, and tailored game pads.
2. Verify only the host (Seat 1 / Full phone) can change difficulty or restart rounds, while non-host players see those controls locked during active play.
3. Open **Crowd** mode or fill seats so an extra phone lands in Watch / spectator mode; start a 10-second live Crowd vote and tap **Cheer** to watch 1-Hz edge-glow pulses on the projected wall.
4. Listen to **Game Kit spatial audio** cues (player voices, start notes, winner tune, end-of-round pulse) and inspect `stage.json` v2 `layout_profile` / `/lumap/stage/audio/*` OSC output.

## What good looks like

- Each phone immediately gets a distinct player color matching its ring/score on the wall, with zero input lag.
- Crowd votes aggregate smoothly at 10 Hz, resolve cleanly on ties or zero votes without stalling the round, and Cheer edge-glows stay visible without obscuring scores.
- Game Kit spatial cues pan cleanly toward the active surface/player and dip background music on big moments.

## Edge cases to poke

- Have a player's phone sleep or drop off Wi-Fi mid-round and verify seat preservation / graceful pause or continuation.
- Try sending a difficulty/restart command from a non-host Guest phone mid-round and verify server rejection (`403`).
- Start a Crowd round where nobody votes before the 10-second timer ends and confirm the safe tie/zero-vote fallback runs cleanly.
