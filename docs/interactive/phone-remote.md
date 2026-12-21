---
updated: 2026-12-21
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

A *Guest remote* may also send the companion a message for everyday room changes, at most one
change every 20 seconds for each paired phone (guests on the link without pairing share one 20
seconds, however many tabs they open); for a second change sooner the companion says on the wall
that guests may ask for one change every 20 seconds, and how long is left. A question such as the time is not a change.
A message with words such as "save", "delete", "scan", "camera", "key", "file", "blackout",
"go live", "stop show" or "undo" in it is refused before the companion sees it, and anything the
companion would ask first about is refused for a guest outright. A guest never starts a Claude
answer (it would be paid for on your key), and a guest's "stop" only stops the companion talking.
A guest cannot say yes to what the companion asks; lumap and your own phone can, once it is paired
(an invite link or a PIN). The full or room link opened without pairing counts as an outside AI
for the companion: it may ask, but its "yes" does nothing.

*Copy remote URL* puts the link on the clipboard for a message. For full access, select *Full remote* and hold **Hold to show PIN** in private. A phone can enter that PIN instead of scanning. After five wrong guesses that phone must wait at least 30 seconds. The wait increases on repeated failures. Ten failures across phones change the PIN. Stopping the remote makes new tokens, so every old link stops working.

**Which network.** *Remote network* chooses the address the links point at. *Automatic* takes the network a phone is most likely on. It leaves out, unless there is nothing else, a **VPN** (a private tunnel over the internet, such as Tailscale) and the networks that programmers' tools make inside the computer (WSL, Hyper-V, Docker), because a phone cannot reach lumap through them. Pick another when the phone is on a different one, and *Rescan networks* after plugging in a cable or joining another Wi-Fi. The choice is remembered.

**If the phone finds nothing.** The **firewall** is the part of Windows that decides which devices may reach a program. It asks once, the first time you start the remote: allow lumap on private networks. More in [Troubleshooting](../reference/troubleshooting.md#the-phone-remotes-page-will-not-open).

**The page.** It stays in step with lumap over one live connection (no polling), so a change made anywhere shows on every phone at once. When the connection drops a slim *Reconnecting...* pill appears at the top, the controls stay where they are, and the page tries again by itself, waiting longer each time; nothing is connected while the phone's screen is off. Tapping a button shows **sent** until lumap finishes it (or **lumap is busy** after two seconds), and a request that lumap could not run or refused says why in a line above the thumb bar. Sliders send while they are dragged, at most every 60 ms, and always their last value. Five tabs, each with its own thumb bar:

- **Show** (thumb bar: **GO**, **Pause show** or **Resume show**, **Hold to stop show** to end playback and music): master level, while a show runs **Pause show** / **Resume show** and a position bar to scrub it (`/cue/pause`, `/cue/resume`, `/cue/seek`), cue list with per-cue **GO**, plus enable toggles (**hold** for each projector output) and level sliders for every projector output and mapped surface by name.
- **Room** (thumb bar: **Turn the scene off**, lamp on or off): **Keep the scene off**, **Auto between shows**, **Evening wind-down** (`/ambient/night`), **Focus mode** (`/ambient/focus`), **Pin screens here** (`/ambient/follower/pin`), **Grab & move in the room** (`/ambient/grab`), one-tap saved **Atmospheres** recall (`/api/ambient/atmospheres/recall`), **Match object** phone camera colour palette sampler (`/api/room/palette`), **Gyro Aim & Dark-Room Touchpad** pointer (`POST /api/pointer/phone`, up to 4 phones with lock beam, grab-to-move, quick pin, and spatial menu trigger; requires HTTPS on iOS for Gyro Aim; each pointer belongs to the phone or game seat that sends it, and during a game a *Guest* or *Game* link may aim and recentre but not press a wall button), **On the Wall** spatial map & grouped inventory with bottom-sheet actions (`POST /api/wall/item/action`), tailored **Widget Control Decks**, **Phone Pocket** ("Take with me" via `POST /api/pocket/pull`) and **Private Second Screen** personal inbox (`POST /api/second-screen/privacy`, `/clear`), **Live Wall Sketchpad** aspect-matched drawing pad with 4-second **Laser Ink** and **Keep Sketch** layers (`/api/sketch/*`), **Spatial Soundboard** mini-map (`/api/soundboard/*`), **Room shortcuts & NFC tags** scoped deep links (`/api/shortcuts`, `/go/<slug>?k=<secret>`), **Cast to wall** (`POST /api/cast` for web links/notes/presets, `POST /api/cast/upload` for photos up to 25 MB / videos up to 250 MB; a photo or film cast through `POST /api/cast` names an upload by its id and lumap opens only files in its upload folder, upward **Flick-to-wall** gesture lock, 5-second Undo, and configurable Surface Drop Rules; **Keep in room** keeps a cast from expiring and copies its photo or film out of the temp folder into a `kept-casts` folder beside the room file, so a clean-up of the temp folder cannot take it), what presence sees (*Somebody in the room*: Active, Greeting, Resting, Dark), the manual override's line with **Resume Auto** (`/ambient/resume`), ambient level, sound volume and style, **Wall notes** (`GET /api/pins`, countdown badges, Enter to pin via `POST /api/pins`, or dismiss via `POST /api/pins/dismiss`), **Room lamp** mode, effect, level and colour (the colour is sent as one value, `/lightbar/rgb`; hidden until a lamp exists), **Nightstand dock** (`/dock`), and a quick **Automations** notice (**Show a message on the wall**, `POST /api/notify`).
- **Companion** (thumb bar: Companion on or off, *Clear card*): One-Box **Talk to Companion** prompt (`POST /api/companion/tell`) with quick chips (*Quiet for an hour*, *Wake up*, *Hide the ambient room pieces*, *Show the room*, *Undo all that*), moods, quick speech (`Say`), cards, the wall pad to move it (dead zones shown), and a live view of what it sees.
- **Game** (thumb bar: **Left**, **Launch**, **Right**): auto-assigned seat & colour badge for up to 8 phones (`POST /api/game/join`), running game score and tailored touch pad (`POST /api/game/input`, forwarded over OSC), a private hand drawer scoped strictly to that player's seat (`/api/game/player/<seat>/private` and `player_private` SSE; no game deals a hand into it yet), host-gated difficulty (**Chill**, **Normal**, **Arcade**; `/game/difficulty`), and *Restart game*.
- **Ask** (thumb bar: **Stop**, **Undo**): the Claude room assistant. Type and press Enter, or tap a ready-made question. A spinner shows while it works, a bar shows the session's cost against its budget, and a notice says when the show is live and Claude can only look. A step that needs your approval says what it is and warns when it would send a camera photo; with photos turned off in lumap it can only be skipped. Only your own paired phone can approve or skip it: the full link opened without pairing counts as an outside AI, and its answer is refused with *Only the owner can answer the Co-Pilot. Pair this phone with lumap, or answer in lumap.* **Stop** ends the run, **Undo** takes back everything the last run changed (never during a show).

**Hold to Blackout** sits at the right of the thumb bar on every tab but Game: hold it for a little over half a second to black out, and again to release. A brush does nothing, so the show cannot be blacked out from a pocket.

**What a name means.** A card that names something you may not know (master level, the cues and **GO**, the room lamp and blackout, the game pad and the game being played, ambient, the companion, the pairing PIN) has one small `?` at its top right, in the title row and away from the controls. Tap it and the card says, under its title, the same sentence this guide's glossary says for each name, with *Read more* to its page here. A `?` only opens and closes that text: it never changes the wall. The sentences come from lumap on the computer, so they work on a show network with no internet; *Read more* opens the online guide, which needs the internet. A `?` sits on a card, so a link only shows those its role may see.

**The warning on the first visit.** A phone's browser requires a secure page (`https` or `localhost`) for *Hold to talk*, the light sensor, and the Wake Lock API, so the QR code opens an `https` address on the port after the remote's own (or a free one when that is taken). lumap makes the certificate itself, on this computer and for its own addresses, so each phone warns about it once. In Chrome tap "Advanced", then "Proceed"; in Safari tap "Show Details", then "visit this website". It warns again when lumap makes a new certificate: about once a year (397 days, with renewal 30 days before expiry), or on a network this computer has not been on before. Its key stays on this computer, beside the settings file. If a browser refuses the Wake Lock after the warning is tapped through (or under battery saver), the page falls back to a silent looping clip after your first tap. If a browser withholds `window.isSecureContext`, *Hold to talk*, or the Wake Lock from a page whose certificate warning was tapped through, the remaining way is a certificate the phone trusts (a configuration profile on iPhone, or a user CA certificate on Android). Real-phone behavior on Android Chrome and iOS Safari still needs on-rig verification.

**The plain link.** When a phone will not go past the warning, use the plain `http` link under the QR code (*Copy plain link*). It opens the same page with the same token. There *Hold to talk* does not appear on the Ask tab (it links to the secure page when one is open), the light sensor is not read, and the page tries to keep the screen on by looping a silent clip from your first tap (the top bar says *Screen stays on*, or *Tap once to keep the screen on* until a lock or clip is active). For the first moment after the remote starts, and whenever the secure address cannot open, the QR code itself is the plain link. Webhooks and the companion's AI clients always use the plain address, because programs refuse a certificate nobody vouches for. An AI client gets a key of its own from the companion studio's Connect AI tab, which lets it do only what was chosen there; the phone links' tokens do not open the AI's endpoint.

A short vibration answers taps on Android; iPhones have none. The page can be added to the phone's home screen; opened from there it may ask for the pairing PIN once.

API requests use JSON (`GET /api/state`, `POST /api/param {address, value}`, `POST /api/cue/go {id?}`, `POST /api/cue/stop {}`); POSTs must send `Content-Type: application/json` from the same origin, blocking cross-site tabs. Requests that carry an action `id` (or `X-Lumap-Action-Id`, using `action_id` on routes with their own `id` field) return `202 {"id"}` and report their result on the stream. `GET /api/v1/events` is the live connection: a `text/event-stream` that sends `state` once, then `patch` with only what changed, `done` with each tracked tap's result, `ask` with the assistant's new steps, scoped `private_inbox` / `player_private` events, and `ping` every three seconds. Every request carries the link's token (the page keeps it in a cookie; scripts send `Authorization: Bearer <token>`), and each token is held to its role.

**Photo upload door (`POST /api/photo/upload`).** Normal JSON routes keep their 64 KB body limit. One-more-look photos, phone-camera stills, and phone filming share a dedicated raw-image door (`Full` and `Room` roles only, same-origin, explicit `Content-Length` up to 16 MB, magic-byte verified JPEG, PNG, or WebP). Optional headers (`X-Lumap-Photo-Purpose`, `X-Lumap-Photo-Tag`, `X-Lumap-Photo-Seq`, `X-Lumap-Photo-Filename`) tag each upload for the caller. It works over both HTTPS and the plain `http://` link so a phone's camera file button works without trusting the self-signed certificate.

**Long uploads.** A photo or film from a phone may take as long as it needs while its bytes keep coming: lumap cuts an upload off only after 20 seconds with nothing arriving, or after 25 minutes in all. Two uploads arrive at a time; a third is answered `503` and can be sent again when one has finished, and the phones keep being answered meanwhile. Any other request must arrive whole within 5 seconds.

**A full room keeps a place for the owner.** However many guest phones are connected, sending slowly or uploading, the owner's link and the *Show* link are answered at once: their requests go ahead of the guests', one of the server's workers answers nobody else, 16 of its 128 connections are kept for the addresses they are used from, and 4 of its 24 live event streams are kept for them. A connection that sends no request and receives nothing for a minute is closed; the page opens a new one by itself.

## Bedside Nightstand Dock

Open `/dock` (or **Nightstand dock** in the Room tab) for a pure `#000000` OLED screen with muted deep-crimson and amber text (zero blue light at night), four large edge-to-edge thumb quadrants (**Wind-Down**, **Mute Room**, **Path Light (60 s)**, and guarded **Blackout** requiring a hold or double-tap), a brightness dimmer slider, and a **Sunrise Wake** slider wired directly to *Last Light*.

## Match object, Sketchpad, Pocket & Shortcuts

- **Match object (`POST /api/room/palette`):** Uses the rear phone camera viewfinder over HTTPS -- or an instant native camera photo picker over plain LAN HTTP with no error banner -- to extract `primary`, `accent`, and `shadow` swatches for *Borrow a Colour*, Room Edge glow, Room Lamp, and Ambient tint.
- **Phone Pocket & Private Second Screen:** Tap **Take with me** on any wall pin, checklist, web link, or Companion answer (`POST /api/pocket/pull`) to store it offline in your phone browser (`http://` and `https://` links are sanitized). Switch on **Keep personal on phone** (`POST /api/second-screen/privacy`) to route personal notifications and full Companion replies exclusively to `Full` / `Room` phones while showing a calm neutral count dot (hidden during Focus) on shared walls; `Guest` and `Game` links cannot view the personal inbox (`403 Forbidden`) and can only read their own joined seat's private drawer, which no game fills yet.
- **Live Wall Sketchpad & Laser Ink (`/api/sketch/*`):** Draws on an aspect-matched wall preview pad mapped flat onto that surface's projector plane, choosing 4-second fading **Laser Ink** or pinned **Keep Sketch** layers (with Undo, Clear, and per-wall guest permissions).
- **Spatial Soundboard (`/api/soundboard/*`):** Drag ambient loops onto walls on the room mini-map or tap a wall corner for a one-shot chime, with an honest Mono / Stereo / Surround hardware capability banner matching your connected audio device. A phone picks a sound from the soundboard it was sent (the built-in sounds and the sound files you gave ambient pieces); any other name is refused, and a room holds at most 16 placed loops.
- **Room shortcuts & NFC tags:** Create scoped local deep links (`/go/<slug>?k=<secret>`) for Atmospheres, Cues, Focus, or Wall Actions that trigger cleanly on tap from iOS Shortcuts, Android Routines, or NFC tags while obeying `LIVE LOCK` during live shows and supporting one-click key revocation or regeneration.

## Known phones

In **Perform -> Control -> Phone remote**, **Known phones** lets lumap remember trusted phones instead of sharing one anonymous link forever:

- **Long-lived cookies & single-use PINs.** Paired phones store a 180-day `lumap_session` cookie (a Guest phone paired with a PIN is let in for 12 hours; the Guest and Game QR codes' links work for as long as lumap runs, or until **Party's over**), rename themselves cleanly (`POST /api/phones/me`), and can enter single-use 10-minute 6-digit role PINs issued from the computer.
- **2-digit Allow gate.** `Full` and `Show` invite links display a matching 2-digit confirmation code on both the phone and computer until you click **Allow** or **Deny**.
- **Link lifetimes & instant disconnect.** Switch new invite links between **10 minutes** and **Until I close it**, kick any individual device with **Remove**, or press **Party's over** to disconnect every `Guest` and `Game` phone immediately with an `event: bye` stream notice: the remembered ones, and also every phone that came in by the Guest or Game QR code or a copy of its link, even one whose page was still opening at that moment. It asks once first, because it cannot be undone: **End the party** goes ahead, **Not yet** or Escape leaves everyone in. The Guest and Game links get new tokens, so the old QR codes, printed ones too, stop working and the codes on the computer show the new links; the full, Show and Room links are kept. A game that is running loses its guest players at once: every seat but the one held by the owner's link is emptied, and so is the crowd of phones waiting for a seat, so the game neither waits for them nor counts them. A phone that goes quiet while it waits in the crowd is let go after 20 seconds too, the same as a player's seat, so the crowd's count is of phones still there.

## Walk the Room

In the **Room** tab (`Full` and `Room` phones), tap **Start Walk the Room** for a 3-step room calibration tour from your couch:

1. **Name walls.** Tap a wall tile or aim with the phone pointer and give each surface a plain-English nickname (`"bed wall"`, `"desk"`, `"door"`).
2. **Sample room light.** Read the browser light sensor (`AmbientLightSensor` on HTTPS) or choose **Pitch Dark**, **Cozy Lamp**, or **Bright Daylight** to tune SafeMap legibility and Evening Wind-Down limits.
3. **Knock speakers.** Tap **Knock next speaker**, aim the phone (or pick a clock place over plain HTTP) toward where you hear the three knocks, and save the calibrated surround layout undoably.

## Screen Cover, Trackpad & Couch Keyboard

Shared live windows and displays (see [Screens and windows](../design/screens.md#cover-and-privacy)) appear in the **Cover** bar across the Room tab: every role can tap **Cover** to black them out (`#000000`), while only **Full** remotes can **Uncover** (except after OS lock/sleep, which requires desktop **Uncover**). When enabled on the computer (**Let phones move the pointer** / **Allow remote keyboard**), Full/Room phones also unlock the OLED **Phone Trackpad** and collapsible **Couch Keyboard & Clipboard Drop** drawer with an inline **Cast this URL** shortcut.

On Windows the moves and keys go through a small helper program that runs beside lumap and
never holds up the picture: each move is passed on at once, and when Windows refuses one (an
administrator window is in front) the phone hears it with the next move. Whether the computer
is locked is checked the same way, four times a second, while a show has a screen in it or a
phone may move the pointer. If the helper stops answering, the phone says so; if it closes,
lumap starts it again a moment later.
