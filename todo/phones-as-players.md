---
id: phones-as-players
title: Your phone is a controller: scan the code, get a colour, play
status: open
priority: 2
area: game
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-control/src/web/auth.rs, crates/lumap-control/assets/remote-companion.js, crates/lumap-control/src/web/routes.rs, crates/lumap-control/src/web/wire.rs, crates/lumap-control/src/web/nics.rs]
depends: [game-everybody-in, remote-cannot-be-hung]
added: 2026-12-15
---
Two audits found this one. From the audit of the remote: today a phone can only go left, right and
launch, so Light Chase cannot be played with one; the last phone to send wins, and one finger
lifting stops the other's paddle (state/game.rs keeps a single phone_steer). Each game says which
pad it wants (paddle, stick or tap) and the page draws that one. On a late network keep the last
direction for 0.2 s, not today's 0.6 s, then centre.

What is wrong: **All phones are one pad, and any guest can end everybody's game.** A phone sends
no name with its input (`lumap-control/src/web/mod.rs:293-300`), every phone with the same link
has the same token (`web/auth.rs:18-22`), and lumap keeps one value for all (`game.rs:447-474`).
Two phones fight over one cursor. A visitor's phone has "Restart game" and the difficulty, and a
changed difficulty starts the game again (`game.rs:536-537`), so one tap ends the round for all.
No phone page can choose, pause or leave a game. The pad is two sliders and four buttons, sent
every 70 ms (`assets/remote-companion.js:93-169`). Seen in code. Proposal this task; until then,
hide Restart and difficulty from the Guest and Game links while a round runs.

The plan: Your phone is a controller.

**What:** the join screen shows a QR code. Each phone that opens it becomes a player of its own:
the page takes that player's colour and turns into one big touch pad and one big button.
**Why the user would notice:** no more hunting for controllers. Six friends play with what is in
their pockets.
**How:**
- `POST /api/game/join` gives a random seat code in an HttpOnly cookie, kept in memory until lumap
  closes. Input carries it, and `GameInputBody` gains a counter so that a late message never
  undoes a newer one.
- The page: drag anywhere moves the cursor as far as the finger moved, a tap or the button
  presses, `navigator.vibrate` for rumble where the browser has it. Send on change, at most 30 a
  second, and a sign of life twice a second while playing. Away for 3 seconds means
  the game that waits for a lost player (`state/game_players.rs`, built).
- The phone shows the score, whose turn it is and, for whoever joined first, the next game. Guests
  lose Restart and difficulty.
- The QR code holds only the Game link, which can do nothing but play. It is on the wall only
  while joining.
**Files:** `lumap-control/src/web/{auth,routes,mod,wire}.rs`, `assets/remote*.{html,js,css}`,
`tests/remote/`, `state/roster.rs`, `arcade/lobby.rs`. **Needs:** `game-everybody-in`.
**Risk and fallback:** a network that keeps phones apart: after 20 s with no join, show what
`nics.rs` knows ("Is the phone on the same Wi-Fi?"). More than eight: they become the crowd (see
`game-the-crowd-has-a-say`).
**Done when:** tests show two cookies moving two cursors, a third phone with a copied link having
its own, and a guest refused a restart; on the rig, finger to cursor is under 150 ms.
**Size:** medium to large. **Value:** 5. **Sure:** 4.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.
