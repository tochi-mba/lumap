---
id: phones-as-players
title: Each phone is a player with its own seat, colour and the right pad, Light Chase included
status: open
priority: 2
area: game
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-core/src/arcade/types.rs, crates/lumap-session/src/state/game.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-control/src/web/wire.rs, crates/lumap-session/src/state/game_input.rs, crates/lumap-session/src/state/room_games.rs, crates/lumap-control/assets/remote-companion.js]
depends: []
added: 2026-12-15
---
What is wrong: **Phones cannot play Light Chase, and two phones fight over one paddle.** Seen in
code. `RemoteCommand::GameInput` (`web/mod.rs:222-231`) has left-right and launch only, while
Light Chase steers up and down too (`arcade/types.rs:55-64`). It also carries no sender:
`state/game.rs:439-483` keeps one `phone_steer`, so the last phone to send wins, and one finger
lifting (`steer: 0`) stops the other's paddle. *Fix*: this task.

The plan: Each phone is a player.

What: in a game each phone gets its own seat, colour and name; controllers and phones share the
same seats. The pad on the phone fits the game: left and right for Room Breaker, a full stick for
Light Chase. Why the user would notice: four friends play with the phones they have; nobody fights
over one paddle. How: the stream gives each phone a number; `GameInput` carries it, with
`steer_y`, `aim: [x, y]` and `buttons`. Replace the single `phone_*` fields by `PhonePads`, a map
from phone to `PadAim` and the time it was last heard, and fold it into the seats `merged` already
makes. Each `GameKind` says how many seats and which pad it wants (`paddle`, `stick`, `tap`), and
the page draws that. A seat goes free after 10 s without a word. Use the open stream's replies or
a WebSocket only if measurement shows 70 ms posts are late; first fix `remote-cannot-be-hung`'s
single thread. Files: `web/{mod,routes,wire}.rs`, `state/{game,game_input,room_games}.rs`,
`crates/lumap-core/src/arcade/types.rs`, `assets/remote-companion.js` split into `remote-game.js`.
Needs: `remote-taps-land-and-say-so`, `remote-sofa-page`. Tell whoever builds the `room-game-*`
tasks, so new games declare their pad. Risk and fallback: Wi-Fi delay: keep the last direction for
0.2 s, not today's 0.6 s, then centre. Done when: a test steers two phones in opposite directions
and both paddles move; Light Chase is won in a test with phone input only. Size: medium. Value 5.
Sure 4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.
