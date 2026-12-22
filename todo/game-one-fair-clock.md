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
**How:** build it on the sound delay that `sound-delay-that-measures-itself` keeps in the preferences (`tool-one-ball` is its hand-set screen), not beside it.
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
**Needs:** `sound-delay-that-measures-itself`.
**Risk and fallback:** somebody taps at random: if the taps spread more than 80 ms, keep the old
value and say so.
**Done when:** a bot that presses exactly on the heard beat with a 220 ms speaker scores full
marks; a camera player 1.4 s late wins the same Cool Wall as with no delay.
**Size:** medium. **Value:** 4. **Sure:** 4.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** crates/lumap-session/src/state/beat.rs (the judging windows), crates/lumap-core/src/arcade/beat.rs, cool.rs and table.rs, crates/lumap-session/src/state/game_input.rs. The speaker's delay is not built here: it comes from todo/sound-delay-that-measures-itself.md.

**UI/UX:**
- Where: the same place as the Sound delay setting that the other to-do adds (one setting, never two). A button beside it: **Check the timing** ("20 seconds: tap with the sound, then with the light").
- On the wall during the check: "Tap any button on each click" (no light), eight clicks; then "Now tap on each flash of the ring" (no sound), eight soft pulses of a ring, one a second, never full white. A bar shows 8 of 8.
- Result in plain words with the number for experts: "Your speaker is 0.22 s late. Games now allow for it." and **Keep** / **Try again**.
- Taps too uneven (spread over 80 ms): "That was too uneven to use. The old value stays." with **Try again**.
- Keyboard and phone can tap too (Space; the phone's big button), but the value is measured for the way of playing that tapped; say which: "Measured with a controller".
- Not offered during a live show (it draws on the wall); the button is greyed and says "Not during a show".
- Undo: **Keep** is one undo step back to the old value.
- Spoken names for the button and the result. The guide: docs/interactive/room-games.md, a short part "If presses feel late". CHANGELOG.md: one line.

**Safety:** the ring pulses once a second, soft-edged and dim; nothing flashes.

**Done looks like, besides the two tests above:** a UI test presses **Check the timing**, feeds sixteen taps through the real controller input and reads the result line; another feeds random taps and reads the refusal.

**Split when taken:** 1. `beat_for_game` gives the beat to draw and the beat to judge, with the pad's and the phone's allowance (bot test). 2. The 20 second check and its words. 3. The camera player in Cool Wall judged on the picture from the moment of the strike.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-game-one-fair-clock.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C16: Needs line and the How sentence now name sound-delay-that-measures-itself, which owns the setting and was already in depends.
