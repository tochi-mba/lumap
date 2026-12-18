---
updated: 2026-12-17
related: [../perform/control.md, ../perform/go-live.md]
---
# Phone remote

**Hold to talk** requests on-device recognition when the browser supports it. If the browser might send audio to a speech service, the page asks first. Decline and type instead. When a local language pack is missing, use the keyboard.

Run the show from a phone: scan a code, and choose what that phone may do.

*Start remote* in Perform (*Control* tab, *Phone remote* card, or `lumap show … --remote-port 8080`) serves the REX-themed web remote on the LAN; scan the QR code with a phone (also collapsible directly inside show mode).

**Who the link is for.** The code starts on **Guest** in both Perform and the live screen. Under *Who is this link for?* pick what the QR code and the address open. Each choice has a token of its own, and lumap holds whoever opens the link to it: a refused request is refused by lumap, not only hidden on the page.

| Link | Opens | Cannot |
|---|---|---|
| *Full remote* | everything, including **Ask** | |
| *Show operator* (`?role=show`) | cues, **GO**, blackout, master, outputs, surfaces, recording | room, companion, game, Ask |
| *Room remote* (`?role=room`) | ambient, room lamp, notices, companion, blackout | cues, master, Ask |
| *Guest remote* (`?role=guest`) | the room lamp, the game pad and its difficulty | everything else |
| *Game pad* (`?role=game`) | the game pad and its difficulty | everything else |

*Copy remote URL* puts the link on the clipboard for a message. For full access, select *Full remote* and hold **Hold to show PIN** in private. A phone can enter that PIN instead of scanning. After five wrong guesses that phone must wait at least 30 seconds. The wait increases on repeated failures. Ten failures across phones change the PIN. Stopping the remote makes new tokens, so every old link stops working.

**Which network.** *Remote network* chooses the address the links point at. *Automatic* takes the network a phone is most likely on. It leaves out, unless there is nothing else, a **VPN** (a private tunnel over the internet, such as Tailscale) and the networks that programmers' tools make inside the computer (WSL, Hyper-V, Docker), because a phone cannot reach lumap through them. Pick another when the phone is on a different one, and *Rescan networks* after plugging in a cable or joining another Wi-Fi. The choice is remembered.

**If the phone finds nothing.** The **firewall** is the part of Windows that decides which devices may reach a program. It asks once, the first time you start the remote: allow lumap on private networks. More in [Troubleshooting](../reference/troubleshooting.md#the-phone-remotes-page-will-not-open).

**The page.** It stays in step with lumap over one live connection (no polling), so a change made anywhere shows on every phone at once. When the connection drops a slim *Reconnecting...* pill appears at the top, the controls stay where they are, and the page tries again by itself, waiting longer each time; nothing is connected while the phone's screen is off. Tapping a button shows **sent** until lumap finishes it (or **lumap is busy** after two seconds), and a request that lumap could not run or refused says why in a line above the thumb bar. Sliders send while they are dragged, at most every 60 ms, and always their last value. Five tabs, each with its own thumb bar:

- **Show** (thumb bar: **GO**, **Pause show** or **Resume show**, **Hold to stop show** to end playback and music): master level, while a show runs **Pause show** / **Resume show** and a position bar to scrub it (`/cue/pause`, `/cue/resume`, `/cue/seek`), cue list with per-cue **GO**, plus enable toggles (**hold** for each projector output) and level sliders for every projector output and mapped surface by name.
- **Room** (thumb bar: **Turn the scene off**, lamp on or off): **Keep the scene off**, **Auto between shows**, **Evening wind-down** (`/ambient/night`), **Focus mode** (`/ambient/focus`), **Pin screens here** (`/ambient/follower/pin`), **Grab & move in the room** (`/ambient/grab`), one-tap saved **Atmospheres** recall (`/api/ambient/atmospheres/recall`), what presence sees (*Somebody in the room*: Active, Greeting, Resting, Dark), the manual override's line with **Resume Auto** (`/ambient/resume`), ambient level, sound volume and style, **Wall notes** (`GET /api/pins`, countdown badges, Enter to pin via `POST /api/pins`, or dismiss via `POST /api/pins/dismiss`), **Room lamp** mode, effect, level and colour (the colour is sent as one value, `/lightbar/rgb`; hidden until a lamp exists), and a quick **Automations** notice (**Show a message on the wall**, `POST /api/notify`).
- **Companion** (thumb bar: Companion on or off, *Clear card*): One-Box **Talk to Companion** prompt (`POST /api/companion/tell`) with quick chips (*Quiet for an hour*, *Wake up*, *Hide the ambient room pieces*, *Show the room*, *Undo all that*), moods, quick speech (`Say`), cards, the wall pad to move it (dead zones shown), and a live view of what it sees.
- **Game** (thumb bar: **Left**, **Launch**, **Right**): the running game's score, the difficulty (**Chill**, **Normal**, **Arcade**; `/game/difficulty`, the same on every phone), a slider across, for games whose cursor goes anywhere also *Up and down*, **Up** and **Down**, and *Restart game* (`POST /api/game/input`, forwarded over OSC for external games).
- **Ask** (thumb bar: **Stop**, **Undo**): the Claude room assistant. Type and press Enter, or tap a ready-made question. A spinner shows while it works, a bar shows the session's cost against its budget, and a notice says when the show is live and Claude can only look. A step that needs your approval says what it is and warns when it would send a camera photo; with photos turned off in lumap it can only be skipped. **Stop** ends the run, **Undo** takes back everything the last run changed (never during a show).

**Hold to Blackout** sits at the right of the thumb bar on every tab but Game: hold it for a little over half a second to black out, and again to release. A brush does nothing, so the show cannot be blacked out from a pocket.

**The warning on the first visit.** A phone's browser only gives *Hold to talk*, the light sensor and a screen that stays awake to pages served over HTTPS, so the QR code opens an `https` address on the port after the remote's own (or a free one when that is taken). lumap makes the certificate itself, on this computer and for its own addresses, so each phone warns about it once. In Chrome tap "Advanced", then "Proceed"; in Safari tap "Show Details", then "visit this website". It warns again when lumap makes a new certificate: about once a year, or on a network this computer has not been on before. Its key stays on this computer, beside the settings file.

**The plain link.** When a phone will not go past the warning, use the plain `http` link under the QR code (*Copy plain link*). It opens the same page with the same token. There *Hold to talk* does not appear on the Ask tab, the light sensor is not read, and the page keeps the screen on by looping a silent clip from your first tap (the top bar says *Screen stays on*, or *Tap once to keep the screen on* until you tap). For the first moment after the remote starts, and whenever the secure address cannot open, the QR code itself is the plain link. Webhooks and the companion's AI clients always use the plain address, because programs refuse a certificate nobody vouches for.

A short vibration answers taps on Android; iPhones have none. The page can be added to the phone's home screen; opened from there it may ask for the pairing PIN once.

API requests use JSON (`GET /api/state`, `POST /api/param {address, value}`, `POST /api/cue/go {id?}`, `POST /api/cue/stop {}`); POSTs must send `Content-Type: application/json` from the same origin, blocking cross-site tabs. Requests that carry an action `id` (or `X-Lumap-Action-Id`, using `action_id` on routes with their own `id` field) return `202 {"id"}` and report their result on the stream. `GET /api/v1/events` is the live connection: a `text/event-stream` that sends `state` once, then `patch` with only what changed, `done` with each tracked tap's result, `ask` with the assistant's new steps, and `ping` every three seconds. Every request carries the link's token (the page keeps it in a cookie; scripts send `Authorization: Bearer <token>`), and each token is held to its role.
