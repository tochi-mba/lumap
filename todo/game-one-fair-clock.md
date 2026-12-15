---
id: game-one-fair-clock
title: Every press is judged by what you heard and saw, also with a late speaker or a slow camera
status: open
priority: 3
area: game
files: [crates/lumap-session/src/state/beat.rs, crates/lumap-session/src/state/editor_ops.rs, crates/lumap-core/src/arcade/types.rs, crates/lumap-session/src/state/game_input.rs]
depends: [sound-delay-that-measures-itself]
added: 2026-12-15
---
The delay of the speaker comes from todo/sound-delay-that-measures-itself.md and
todo/tool-one-ball.md: one setting for all three, never a second one.

What is wrong: **Nothing allows for a late speaker, projector or camera.** lumap knows how far its
player has got, but not how late a Bluetooth speaker or a projector is. The to-do `tool-one-ball`
says the same and plans the setting. Beat Catch judges a press within 0.18, 0.14 or 0.10 seconds
(`beat.rs:79-106`), so a speaker a fifth of a second late makes every honest press a miss. A
camera player in Cool Wall is judged where their hand was one delay ago. Seen in code; how bad it
feels needs the wall. Proposal this task.

The plan: One fair clock.

**What:** a 20 second check, "tap with the sound, tap with the light", and from then on a press is
judged against what you heard and saw, not against what the computer had sent.
**Why the user would notice:** Beat Catch feels right through the Bluetooth speaker.
**How:** build it on the `Sound delay` that `tool-one-ball` adds, not beside it.
- Eight taps with clicks and no light, then eight with light and no clicks. The middle value of
  each. The **difference** between them is how late the sound is against the picture; a person's
  own habit of tapping early cancels out.
- `beat_for_game` gives two counts: the beat to draw (so that the note lands when it is heard) and
  the beat to judge by.
- Each way of playing has its own allowance: pad none, phone half its measured round trip (at most
  150 ms), camera `camera_lag`. A camera player in Cool Wall is judged on the camera's picture
  **from the moment of the strike**; the wall holds its breath until that picture is here.
- The same speed for stick, touchpad and phone; a tie is a tie.
**Files:** `state/editor_ops.rs`, `arcade/{beat,cool,table,types}.rs`, `state/game_input.rs`, the
settings.
**Needs:** `tool-one-ball`.
**Risk and fallback:** somebody taps at random: if the taps spread more than 80 ms, keep the old
value and say so.
**Done when:** a bot that presses exactly on the heard beat with a 220 ms speaker scores full
marks; a camera player 1.4 s late wins the same Cool Wall as with no delay.
**Size:** medium. **Value:** 4. **Sure:** 4.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.
