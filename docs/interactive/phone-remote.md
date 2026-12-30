---
updated: 2026-12-30
related: [../perform/control.md, ../perform/go-live.md]
---
# Phone remote

Run the show from a phone: scan a code, and choose what that phone may do.

**Warning:** the phone remote runs over your local Wi-Fi, and the plain `http://` link sends
tokens and taps unencrypted. Use it only on a network you trust, never on public Wi-Fi, and rotate
or stop links (**End this link** or **Party's over**) when guests leave. lumap enforces role tokens
on the server, blocks cross-site browser requests, and caps uploads and wrong PIN guesses.

**Hold to talk** requests on-device recognition when the browser supports it. If the browser might
send audio to a speech service, the page asks first. Decline and type instead. When a local
language pack is missing, use the keyboard.

*Start remote* in Perform (*Control* tab, *Phone remote* card, or `lumap show … --remote-port 8080`) serves the REX-themed web remote on the LAN; scan the QR code with a phone (also collapsible directly inside show mode).

**Who the link is for.** The code starts on **Guest** in both Perform and the live screen. Under *Who is this link for?* pick what the QR code and the address open. Each choice has a token of its own, and lumap holds whoever opens the link to it: a refused request is refused by lumap, not only hidden on the page.

| Link | Opens | Cannot |
|---|---|---|
| *Full remote* | everything, including **Ask**, the **Hands** switch (`/camera/hands`), the read-only beam dimming status line, and the last-night resume note (**Noted**) | |
| *Show operator* (`?role=show`) | cues, **GO**, blackout, master, outputs, surfaces, room effects' big moments, and the last-night resume note (**Noted**) | recording, room, companion, game, Ask, Hands |
| *Room remote* (`?role=room`) | ambient, room lamp, notices, companion, blackout, the **Hands** switch (`/camera/hands`), room effects' big moments | cues, master, Ask |
| *Guest remote* (`?role=guest`) | the room lamp, the game pad, its difficulty, and Pause/Resume while seated | everything else |
| *Game pad* (`?role=game`) | the game pad, its difficulty, and Pause/Resume while seated | everything else |

A *Guest remote* can only ask the companion read-only questions (such as the time or what it can
do) and read written answers; it can never change the room, end quiet or focus, move the
companion, or make it speak aloud. Guest questions are limited to 6 a minute per phone and 20 a
minute across the guest link (joining again does not reset the link limit), and appear in the
companion event feed marked as a guest's (`A guest says: ...`). A guest cannot say yes to what
the companion asks; lumap and your own phone can, once it is paired (an invite link or a PIN).
A full or room link opened without pairing counts as an outside AI for the companion (including
words typed through `/api/keyboard` with `target_kind: "companion"`): it may ask, but its "yes"
does nothing. Your own phone's yes does not count for lumap's own controls (storing a cue,
adding, renaming or restyling a surface, a calibration overlay, opening or closing a projector
window): the phone says "That needs a yes at the computer: answer it in lumap, where the question
is still waiting." and the question waits in lumap.

*Copy remote URL* puts the link on the clipboard for a message. The *Guest remote* QR code uses
plain `http://` so guests never meet a certificate warning, while *Full remote* stays on `https://`
when available. Scanning a lower-role code (such as a Guest code) never demotes a phone that already
holds a higher or paired cookie. Use **End this link** beside a role's link to rotate that role's
token and sign out phones using it right away. Only a *Full remote* can cover or uncover every
screen; Master and the show-position bar act on a drag, not a stray tap. One-tap shortcut pages
(`/go/<id>`) show a **Do it** button and do nothing on open or reload. For full access, select *Full remote* and hold **Hold to show PIN** in private. A phone can enter that PIN instead of scanning. After five wrong guesses that phone must wait at least 30 seconds. The wait increases on repeated failures. Ten failures across phones change the PIN. Stopping the remote makes new tokens, so every old link stops working.

**Which network.** *Remote network* chooses the address the links point at. *Automatic* takes the network a phone is most likely on. It leaves out, unless there is nothing else, a **VPN** (a private tunnel over the internet, such as Tailscale) and the networks that programmers' tools make inside the computer (WSL, Hyper-V, Docker), because a phone cannot reach lumap through them. Pick another when the phone is on a different one, and *Rescan networks* after plugging in a cable or joining another Wi-Fi. The choice is remembered.

**If the phone finds nothing.** The **firewall** is the part of Windows that decides which devices may reach a program. It asks once, the first time you start the remote: allow lumap on private networks. More in [Troubleshooting](../reference/troubleshooting.md#the-phone-remotes-page-will-not-open).

**The page.** It stays in step with lumap over one live connection (no polling), so a change made anywhere shows on every phone at once. When the connection drops, a slim *Reconnecting...* pill at the top says how long lumap has been out of reach, the controls stay where they are but dimmed, and the page tries again by itself, waiting longer each time; nothing is connected while the phone's screen is off. What you press while it is out of reach is not sent, then or later: the page says so, and shows how things really are as soon as lumap is back. A page that was out of sight sends nothing either until lumap has told it how things stand, and a press still on its way when the page goes out of sight is given up. Only Blackout is still tried. Tapping a button shows **sent** until lumap finishes it. After two seconds with no answer the page says *No answer yet. Look at the wall before you press it again.*, and if the tap went through after all it says that too. A request that lumap could not run or refused says why in a line above the thumb bar. Sliders send while they are dragged, at most every 60 ms, and always their last value. **Master** and the show's **Position** bar move on a drag only: a thumb that lands on the track changes nothing and the page says *Drag the slider to change it*, as **Stop** needs a hold. The arrow keys still move them.

**A full room.** Twenty visitors and players can be connected at once; four more places are kept for Room links and four for the owner and the show operator, so a party never shuts them out. A phone that comes after that sees that the room is full and can press **Try again**, and gets in by itself within about 15 seconds of someone leaving.

**Scanning a second code.** A phone keeps what it has when it opens a link for less: the owner's phone that scans the wall's Guest code, or follows a guest link from a message or another site, stays the owner and sees a message confirming it. A link for more (a guest who opens the owner's link) raises the phone as before.

**What you type stays yours.** A change made somewhere else never replaces the words you are typing, moves a slider under your finger or closes a sheet you are reading. When the same note was changed elsewhere meanwhile, a line under the field says so and **Use the new words** takes them. When it was removed, the sheet says that and **Pin it again** puts your words back on the wall.

**When a phone is no longer let in.** A phone you removed, a link that has ended and a full link that needs its PIN each show one card with the reason and one thing to do (**Try again**, or the PIN). Nothing else is left on the page: no controls, no notes, no names.

Five tabs, each with its own thumb bar:

- **Show** (thumb bar: **Back**, **GO**, **Pause show** or **Resume show**): **GO** and **Back** carry the name of the cue they fade to. lumap works that out, so it is right in a list that loops or has hits **GO** passes over. **Back** is the same as in lumap: the cue before, or this one from its start when it has run for a while (`/cue/back`). A second **GO** while the first is on its way is ignored. lumap runs only the cue the button named: when somebody else pressed first, or the list changed, nothing runs, and the phone says which cue is next now. While the countdown before the show runs, the button says "GO NOW", how many seconds it skips, and the cue. A button that can do nothing now is dimmed, and says why when you press it (*Nothing is running to pause.*). Above the list: master level, the cue that is on now, **Pause show** / **Resume show**, **Hold to stop show** to end playback and music, and a position bar to scrub a running show (`/cue/pause`, `/cue/resume`, `/cue/seek`). The cue list has a **GO** for each cue and keeps the running cue in view, except for a few seconds after you scroll it yourself; then enable toggles (**hold** for each projector output) and level sliders for every projector output and mapped surface by name.
- **Room** (thumb bar: **Turn the scene off**, lamp on or off): what you use most is on the first screen, and the rest waits under *More*; see [The Room tab](#the-room-tab).
- **Companion** (thumb bar: Companion on or off, *Clear card*): One-Box **Talk to Companion** prompt (`POST /api/companion/tell`) with quick chips (*Quiet for an hour*, *Wake up*, *Hide the ambient room pieces*, *Show the room*, *Undo all that*), a question answered with one press (below), moods, quick speech (`Say`), cards, the wall pad to move it (dead zones shown), and a live view of what it sees.
- **Game** (thumb bar: **Play**, and in the game **Left**, **Launch**, **Right**): opening the page only shows the game. **Play** takes a seat (up to 8 phones, `POST /api/game/join`), and a band says which player you are and your colour on the wall, such as "You are Player 2" and "Your colour is blue." When every seat is taken you are in line for the next free one. Drag on the big pad to steer (`POST /api/game/input`, forwarded over OSC). **Leave game** gives the seat to the next person at once. The phone sends nothing between rounds, and you keep your seat for the next round. It also sends nothing while its screen is off: the game waits for you, and after 20 seconds your seat goes to somebody else and you press **Play** again. The owner's phone can restart the game without taking a seat. **Watch** makes you part of the crowd: when a vote opens there are two big buttons and the seconds left, and **Cheer** any time. A vote that lumap could not count is taken back with the reason, so you can vote again. There is also a private hand drawer scoped strictly to that player's seat (`/api/game/player/<seat>/private` and `player_private` SSE; no game deals a hand into it yet), host-gated difficulty (**Chill**, **Normal**, **Arcade**; `/game/difficulty`), **Pause game** / **Resume game** for every seated player (which says who paused the round, cannot resume during Blackout, and lets phones-only parties resume after Blackout lifts; `/game/pause`, `/game/resume`), and **Hold to restart game** (always a hold, never a single tap, even at score 0).
- **Ask** (thumb bar: **Stop**, **Undo**): the Claude room assistant. Type and press Enter, or tap a ready-made question. A spinner shows while it works, a bar shows the session's cost against its budget, and a notice says when the show is live and Claude can only look. A step that needs your approval says what it is and warns when it would send a camera photo; with photos turned off in lumap it can only be skipped. Only your own paired phone can approve or skip it: the full link opened without pairing counts as an outside AI, and its answer is refused with *Only the owner can answer the Co-Pilot. Pair this phone with lumap, or answer in lumap.* **Stop** ends the run, **Undo** takes back everything the last run changed (never during a show).

**The companion's question.** When the companion asks before it does something, the Companion tab gets a dot, and the tab shows the question with **Yes, do it** and **No, leave it**. The question is there for a minute, as long as lumap waits for the answer; for the first moment the buttons do nothing, so a thumb already on its way does not answer. Your answer goes to the question you saw: when the companion has asked something else since, nothing happens and the phone says so. Only a phone lumap knows by name may say yes. Another phone sees how to get a name instead of the buttons. Some things only the computer can allow, and lumap then says so.

**Hold to Blackout** sits at the right of the thumb bar on every tab but Game, and while the wall is blacked out it is on the Game tab too, so any tab can bring the picture back. It stays in reach while an item's sheet is open, and nothing else the phone is waiting for holds it up. Hold it for a little over half a second to black out, and again to release. A shaky thumb is fine; one that slides well off the button does nothing. If lumap does not answer within 5 seconds the phone gives up and says "Blackout not sent", so it never comes late; look at the wall and use the computer. A brush does nothing, so the show cannot be blacked out from a pocket.

**On its side, or with large text.** Turn the phone and the thumb bar stands at the right edge, so the page keeps its height. The page can be enlarged to 200 % without anything being cut off, and moves nothing by itself when the phone asks for reduced motion.

**What a name means.** A card that names something you may not know (master level, the cues and **GO**, the room lamp and blackout, the game pad and the game being played, ambient, the companion, the pairing PIN) has one small `?` at its top right, in the title row and away from the controls. Tap it and the card says, under its title, the same sentence this guide's glossary says for each name, with *Read more* to its page here. A `?` only opens and closes that text: it never changes the wall. The sentences come from lumap on the computer, so they work on a show network with no internet; *Read more* opens the online guide, which needs the internet. A `?` sits on a card, so a link only shows those its role may see.

**The warning on the first visit.** A phone's browser requires a secure page (`https` or `localhost`) for *Hold to talk*, the light sensor, and the Wake Lock API, so the QR code opens an `https` address on the port after the remote's own (or a free one when that is taken). lumap makes the certificate itself, on this computer and for its own addresses, so each phone warns about it once. In Chrome tap "Advanced", then "Proceed"; in Safari tap "Show Details", then "visit this website". It warns again when lumap makes a new certificate: about once a year (397 days, with renewal 30 days before expiry), or on a network this computer has not been on before. Its key stays on this computer, beside the settings file. If a browser refuses the Wake Lock after the warning is tapped through (or under battery saver), the page falls back to a silent looping clip after your first tap. If a browser withholds `window.isSecureContext`, *Hold to talk*, or the Wake Lock from a page whose certificate warning was tapped through, the remaining way is a certificate the phone trusts (a configuration profile on iPhone, or a user CA certificate on Android).

**The plain link.** When a phone will not go past the warning, use the plain `http` link under the QR code (*Copy plain link*). It opens the same page with the same token. There *Hold to talk* does not appear on the Ask tab (it links to the secure page when one is open), the light sensor is not read, and the page tries to keep the screen on by looping a silent clip from your first tap (the top bar says *Screen stays on*, or *Tap once to keep the screen on* until a lock or clip is active). For the first moment after the remote starts, and whenever the secure address cannot open, the QR code itself is the plain link. Webhooks and the companion's AI clients always use the plain address, because programs refuse a certificate nobody vouches for. An AI client gets a key of its own from the companion studio's Connect AI tab, which lets it do only what was chosen there; the phone links' tokens do not open the AI's endpoint.

A short vibration answers taps on Android; iPhones have none. The page can be added to the phone's home screen; opened from there it may ask for the pairing PIN once.

API requests use JSON (`GET /api/state`, `POST /api/param {address, value}`, `POST /api/cue/go {id?}` (or `{expect, skips}`: the next cue, only if it is the one with that id, and `skips` when a countdown is to be skipped), `POST /api/cue/back {expect}`, `POST /api/cue/stop {}`); POSTs must send `Content-Type: application/json` from the same origin, blocking cross-site tabs. Requests that carry an action `id` (or `X-Lumap-Action-Id`, using `action_id` on routes with their own `id` field) return `202 {"id"}` and report their result on the stream. `GET /api/v1/events` is the live connection: a `text/event-stream` that sends `state` once, then `patch` with only what changed, `done` with each tracked tap's result, `ask` with the assistant's new steps, scoped `private_inbox` / `player_private` events, and `ping` every three seconds. Every request carries the link's token (the page keeps it in a cookie; scripts send `Authorization: Bearer <token>`), and each token is held to its role.

**Photo upload door (`POST /api/photo/upload`).** Normal JSON routes keep their 64 KB body limit; this is a raw-image door (`Full` and `Room` roles only, same-origin, explicit `Content-Length` up to 16 MB, magic-byte verified JPEG, PNG, or WebP, rate-limited to 12 uploads per minute per sender). Optional headers (`X-Lumap-Photo-Purpose`, `X-Lumap-Photo-Tag`, `X-Lumap-Photo-Seq`, `X-Lumap-Photo-Filename`) tag each upload. Photos tagged `X-Lumap-Photo-Purpose: flick` (or `wall_throw` / `throw`) are drained by lumap's remote poll loop and placed onto the aimed surface (matching `X-Lumap-Photo-Tag` when it names a mapped surface, else the first surface). Guest-tagged flicks never appear on the wall automatically and ask the host first (*A guest sent a photo. Show it?*). It works over both HTTPS and the plain `http://` link so a phone's camera file button works without trusting the self-signed certificate.

**Long uploads.** A photo or film from a phone may take as long as it needs while its bytes keep coming: lumap cuts an upload off only after 20 seconds with nothing arriving, or after 25 minutes in all. Two uploads arrive at a time; a third is answered `503` and can be sent again when one has finished, and the phones keep being answered meanwhile. Any other request must arrive whole within 5 seconds.

**A full room keeps a place for the owner.** However many guest phones are connected, sending slowly or uploading, the owner's link and the *Show* link are answered at once: their requests go ahead of the guests', one of the server's workers answers nobody else, 16 of its 128 connections are kept for the addresses they are used from, and 4 of its 28 live event streams are kept for them. Another four places are reserved for Room links when guests and players fill their allotment. A connection that sends no request and receives nothing for a minute is closed; the page opens a new one by itself.

## The Room tab

The first screen has what a room needs every day:

- **The scene**: your saved looks, one press each (`/api/ambient/atmospheres/recall`), its brightness, and its sound with **Mute**. When you changed something by hand, the line above says so and **Resume Auto** (`/ambient/resume`) gives the room back.
- **Room lamp**: brightness and five colours. **More for the lamp** has the mode, the effect and any colour (sent as one value, `/lightbar/rgb`). The card is there when lumap has a lamp.
- **Good night** (`/ambient/night`): the walls go warm and dim. Press again to end it. While a show runs it says that it starts when the show ends.
- **Friends are here** (`/ambient/friends`): only the names of apps go on the wall, no messages, until the time it says. A one-tap *Full* or *Room* link can turn it on, while only this computer or a paired *Full* or *Room* phone can end it (unpaired links see "Ask at the computer to end this."); see [Friends are here](../ambient/notifications.md#friends-are-here).
- **Send a photo**: see below.
- **Open the bedside screen**: see [the next section](#bedside-nightstand-dock).
- **Hands** (*Full* and *Room* links only): **Hands on** / **Hands off** switches camera hand tracking (`/camera/hands`). Guest, Show and Game links do not see it and are refused if they send it.

On the *Full remote* only, a read-only line at the top shows when beam dimming is active (*Dimming on people: on*) or when the camera is lost (*Dimming on people: camera lost*). It has no control.
On the *Full remote* and *Show operator* links, when last night's show is waiting for a projector or found one moved, a status line appears at the top of the **Show** tab with the same words as the app and a **Noted** button that clears it in both places.
On the *Full remote*, *Show operator* and *Room remote* links, while a Set up test card or tool is on the wall, a status line says which one and where (for example, *On the wall: Grid, on projector left.*) with **Take it off** (`POST /api/tool/take-off`), which takes it off with no undo step and says *Taken off.* Guest and Game links never see it and are refused.

Everything else is under *More*. Each group says in one line what is in it, and a group with nothing in it for this phone is not shown:

- **On the walls**: a small map with everything that is up, to move it, change it, take it off or take it with you (`POST /api/wall/item/action`); *Big moment now*, a button for each room effect that has one (`/source/<id>/moment`; see [Room effects](../design/room-effects.md#big-moment-now)); and the light on the room's edges.
- **Put something up**: **Send to a wall** for a link, a note, a photo, a film or a preset, with a button or by flicking up; [**Web pages and windows**](#web-pages-and-shared-windows); **Wall notes** (`/api/pins`); and **Show a message on the wall** (`POST /api/notify`).
- **More for the scene**: what lumap notices (*Presence:* active, greeting, resting or dark), **Keep the scene off**, **Scene between shows**, **Pin screens here** (`/ambient/follower/pin`), **Grab & move in the room** (`/ambient/grab`), **Focus mode** (`/ambient/focus`), saving the room as it is now, and the style.
- **Point and draw**: point a light at the walls (`POST /api/pointer/phone`, up to 4 phones), by moving the phone (iPhones need the secure page for that) or with a finger; and draw on a wall. Each pointer belongs to the phone or game seat that sends it, and during a game a *Guest* or *Game* link may aim and recentre but not press a wall button.
- **The computer**: cover its screens, and use its mouse and keyboard.
- **Sounds**: play a sound from one wall (`/api/soundboard/*`).
- **Kept on this phone**: things you took with you, and personal messages.
- **Set up the room**: [Walk the Room](#walk-the-room), **Match object**, and shortcuts and tags.
- **This phone**: the name lumap calls it.

**Send a photo.** Choose a photo or a film. The phone shows it to you first; nothing has been sent yet. Pick the wall, and press the button that names it, such as "Send to Bed wall". For five seconds **Take it off again** takes back that photo and nothing else: what was changed in lumap meanwhile stays. When something changed on the same wall since, the photo is left up and the phone says so; take it off under *More*, **On the walls**. Closing the sheet, or putting the phone away, while a photo is still on its way gives it up, so it never turns up later. Through **Send a photo**, photos may be up to 25 MB and films up to 250 MB (`POST /api/cast/upload`; a photo or film cast through `POST /api/cast` names an upload by its id, and lumap opens only files in its upload folder). The raw flick/photo upload door (`POST /api/photo/upload`) accepts magic-byte verified JPEG, PNG, and WebP images up to 16 MB. **Keep in room** in the panel under *More* keeps one from expiring and copies it out of the temp folder into a `kept-casts` folder beside the room file, so a clean-up of the temp folder cannot take it.

**What a guest sees.** A guest is met with a short welcome that names only what works at that moment: the lamp, a game with **Join the game**, or a wall to draw on with **Draw on the wall**. It changes by itself when a game starts.

**Give the phone a name.** Under *More*, **This phone** shows what lumap calls this phone. Type another name and press **Save name**; the computer shows it under [Known phones](#known-phones). A phone that came in by a plain link has no name yet: press **Make 10-minute PIN** on the computer, and type its 6 digits there.

## Bedside Nightstand Dock

Press **Open the bedside screen** in the Room tab, or open `/dock`. The page is black (`#000000`) with amber words and almost no blue light: a clock, and four large buttons, **Good night**, **Mute the room**, **Path Light** (a glow on the floor for 60 seconds) and **Blackout**. Blackout asks for a hold or two taps; a button at the bottom changes that to one tap.

After 20 seconds untouched the page dims itself, and only the clock and the four names stay. The first touch wakes it and presses nothing, so a hand looking for the phone changes nothing. Blackout is the exception: it works at once. **This screen** sets how bright the page is, and never makes it too dark to read. **Sunrise Wake** sets when the light comes back in the morning. **Back to the remote** leads back.

When lumap cannot be reached the page says so, and a press that did not arrive is taken back on the screen and never sent later.

## Match object, Sketchpad, Pocket & Shortcuts

- **Match object (`POST /api/room/palette`):** Uses the rear phone camera viewfinder over HTTPS - or an instant native camera photo picker over plain LAN HTTP with no error banner - to extract `primary`, `accent`, and `shadow` swatches for *Borrow a Colour*, Room Edge glow, Room Lamp, and Ambient tint. A show with *Borrow a Colour* in it then says "Borrowed yellow." on the computer, as it does for a thing held in the ring on the wall. While a show runs nothing is changed, and the computer says so.
- **Phone Pocket & Private Second Screen:** Tap **Take with me** on any wall pin, checklist, web link, or Companion answer (`POST /api/pocket/pull`) to store it offline in your phone browser (`http://` and `https://` links are sanitized). Switch on **Keep personal messages here** (`POST /api/second-screen/privacy`) to route personal notifications and full Companion replies exclusively to paired `Full` / `Room` phones while showing a calm neutral count dot (hidden during Focus) on shared walls; unpaired `Full` / `Room` links receive a redacted notice without message text or codes, and `Guest` and `Game` links cannot view the personal inbox (`403 Forbidden`) and can only read their own joined seat's private drawer, which no game fills yet.
- **Live Wall Sketchpad & Laser Ink (`/api/sketch/*`):** Draws on an aspect-matched wall preview pad mapped flat onto that surface's projector plane, choosing **Fades away** (4 seconds) or **Stays**, with Undo, Clear, and per-wall guest permissions.
- **Spatial Soundboard (`/api/soundboard/*`):** Drag ambient loops onto walls on the room mini-map or tap a wall corner for a one-shot chime, with an honest Mono / Stereo / Surround hardware capability banner matching your connected audio device. A phone picks a sound from the soundboard it was sent (the built-in sounds and the sound files you gave ambient pieces); any other name is refused, and a room holds at most 16 placed loops.
- **Room shortcuts & NFC tags:** Create scoped local deep links (`/go/<slug>?k=<secret>`) for Atmospheres, Cues, Focus, or Wall Actions that trigger cleanly on tap from iOS Shortcuts, Android Routines, or NFC tags while obeying `LIVE LOCK` during live shows and supporting one-click key revocation or regeneration. Shortcut presses on the phone page use the same link rules as every other press: they are dropped when the page goes out of sight and are not sent while waiting for lumap.

## Known phones

In **Perform > Control > Phone remote**, **Known phones** lets lumap remember trusted phones instead of sharing one anonymous link forever:

- **Long-lived cookies & single-use PINs.** Paired phones store a 180-day `lumap_session` cookie (a Guest phone that joined by an invite link or a PIN is let in for 12 hours; the Guest and Game QR codes' links work for as long as lumap runs, or until **Party's over**), rename themselves under *More*, **This phone** (`POST /api/phones/me`), and can enter single-use 10-minute 6-digit role PINs issued from the computer.
- **How many phones.** lumap remembers up to 256 phones and keeps up to 16 waiting for **Allow**. One invite link lets in up to 64 phones without **Allow**; after that it says *This invitation has let in as many phones as it can. Ask the owner for a new link.* These limits are far more than a party brings: they are there so that a link opened over and over cannot fill the computer. When 256 phones are remembered, a phone joining by an invite link or PIN without **Allow** (Room, Guest or Game) is told *This computer already remembers as many phones as it can. Ask the owner to say Party's over or remove a phone, then try again.* A PIN tried then is used up, so ask for a new one. A phone you press **Allow** for always gets in. It takes the place of the quietest Guest or Game phone, or if there are none, the quietest Room phone, then Show phone. It replaces a Full phone only when every phone is Full. The quietest phone is the one heard from longest ago, and a phone with its page open counts as heard from, so the wall's own display, which keeps one page open for hours, is never taken for a phone that went home. In the same way, a game's crowd keeps up to 128 phones in line for a seat, and the sketchpad gives up to 256 phones a colour of their own. A guest's sketchpad shows only the walls the guest may draw on.
- **It also ends a party.** While a [party right now](../perform/party.md) is on, **Party's over** stops its show too, and what you had open comes back.
- **2-digit Allow gate.** `Full` and `Show` invite links display a matching 2-digit confirmation code on both the phone and computer until you click **Allow** or **Deny**.
- **Invite links.** Pick the remote above (Guest, Room, ...) and how long the link stays open, **10 minutes** or **Until I close it**, then press **Make an invite link** and **Copy invite link**, and send it to a phone on the same Wi-Fi. The phone that opens it is let in with that remote and nothing more, and remembered. The code is taken out of the phone's address bar and history at once. The card lists the links that are open; **Close this link** ends one, and the phones it let in stay. A link that has ended says *This invitation has ended: its time was up, or it was closed. Ask the owner for a new link.* A phone that is already in never loses anything by opening a link: a Full, Show or Room phone that opens a Guest or Game link stays what it is, and says so.
- **Instant disconnect.** Kick any individual device with **Remove**, or press **Party's over** to disconnect every `Guest` and `Game` phone immediately with an `event: bye` stream notice: the remembered ones (their open invite links end too), and also every phone that came in by the Guest or Game QR code or a copy of its link, even one whose page was still opening at that moment. It asks once first, because it cannot be undone: **End the party** goes ahead, **Not yet** or Escape leaves everyone in. The Guest and Game links get new tokens, so the old QR codes, printed ones too, stop working and the codes on the computer show the new links; the full, Show and Room links are kept. A game that is running loses its guest players at once: every seat but the one held by the owner's link is emptied, and so is the crowd of phones waiting for a seat, so the game neither waits for them nor counts them. A guest's tap that was already on its way when you pressed it is dropped too, with a line in the log, whatever it asked: a join or a move, so nobody sits down again after the party has ended; a sketch stroke, so nothing a guest drew a moment before appears on the wall (strokes kept before **Party's over** stay until you clear them); a crowd vote or cheer, or the lamp's colour. A crowd vote that is open ends at once without being counted, since its votes are of the phones that just went home, and the game decides for itself until the next vote opens. A phone you remove or let in at the computer goes or comes at once; lumap writes the list of phones to its file a moment later, and closing lumap waits up to 2 seconds for that, so a phone removed just before you close stays removed. If the file cannot be written, the status line says so. Your own links are never stopped this way. A phone that goes quiet while it waits in the crowd is let go after 20 seconds too, the same as a player's seat, so the crowd's count is of phones still there.

## Walk the Room

In the **Room** tab (`Full` and `Room` phones), open *More*, **Set up the room**, and press **Start** under *Walk the Room*. It has three short steps:

1. **Name walls.** Tap a wall tile or aim with the phone pointer and give each surface a plain-English nickname (`"bed wall"`, `"desk"`, `"door"`).
2. **Sample room light.** Read the browser light sensor (`AmbientLightSensor` on HTTPS) or choose **Pitch Dark**, **Cozy Lamp**, or **Bright Daylight** to tune SafeMap legibility and Evening Wind-Down limits.
3. **Knock speakers.** Tap **Knock next speaker**, aim the phone (or pick a clock place over plain HTTP) toward where you hear the three knocks, and save the calibrated surround layout undoably.

## Screen Cover, Trackpad & Couch Keyboard

Shared live windows and displays (see [Screens and windows](../design/screens.md#cover-and-privacy)) are covered from the Room tab, under *More*, **The computer**: every role can press **Cover every screen** to black them out (`#000000`), while only **Full** remotes can **Uncover** (except after OS lock/sleep, which requires desktop **Uncover**). When enabled on the computer (**Let phones move the pointer** / **Allow remote keyboard**), Full/Room phones also unlock the black trackpad under *Pointer* and collapsible **Keyboard** drawer with an inline **Cast this URL** shortcut.

On Windows the moves and keys go through a small helper program that runs beside lumap and
never holds up the picture: each move is passed on at once, and when Windows refuses one (an
administrator window is in front) the phone hears it with the next move. Whether the computer
is locked is checked the same way, four times a second, while a show has a screen in it or a
phone may move the pointer. If the helper stops answering, the phone says so; if it closes,
lumap starts it again a moment later.

## Web pages and shared windows

With the **Full** link, a phone can put a web page on a surface and then work it: a film from YouTube, a recipe, a scoreboard.

**Put a page on the wall.** In the **Room** tab, open *More* and **Put something up**, and find **Web pages and windows**, or press **+ Web page** on an empty surface under **On the walls**. Paste the link. Words round it, as the share button of an app adds them, do no harm. Choose the surface and press **Put it on** with its name. The computer asks whether this phone may, and the card says so until somebody answers there; that takes at most a minute. After a no, the phone can ask again in half a minute. When a page cannot open, the card says why and offers **Show the link as a QR code**, so that somebody can open it on a phone of their own.

**Work a window.** Every page and window on the wall is listed there and under its surface. Press it to open its controls. The phone has to be paired: choose **Full remote** in **Perform > Control > Phone remote** on the computer, press **Make 10-minute PIN**, and type that PIN into the box the phone shows. Then press **Ask the computer**. After the yes you see the window, about twice a second:

- **Tap** on the picture to press there. A ring shows at once where your finger was. It fills when the press landed and turns into a red dashed ring when it did not, with the reason under the picture.
- **Drag** on the picture to scroll the window. Two fingers still zoom the phone's page.
- **The buttons** play or pause, go 10 seconds back or on, go to the next film, fill the screen and change the sound. A window lumap knows no player in has only the sound.
- **Type into the window** sends what you wrote; Enter on the phone's keyboard also presses Enter. The box is emptied as it is sent. **Hide what I type** shows dots for a password, and those words are not put back when they did not arrive.
- **More keys and presses** has the other keys, scrolling without dragging, the double press and the right button.
- **Take the page off the wall** asks first, then brings back what the surface showed before.

If lumap cannot be reached, the picture is greyed and nothing you press is kept for later. The picture stops while the phone is locked or the controls are closed. Stopping phones on the computer takes back every yes at once, including phones that were always allowed to open pages, and tells each of them so they go back to asking. Who may do what, and what stops a phone, is in [Use a shared window from a phone](../design/screens.md#use-a-shared-window-from-a-phone).

The routes are `GET /api/window` (what this phone may do, and how its last request went), `GET /api/window/picture?screen=<id>`, `POST /api/page/open` with `url` and `surface`, `POST /api/page/close`, and `POST /api/window/ask`, `/tap`, `/scroll`, `/type` and `/button`. The window's picture is sent only to a phone with the yes for that window, when shared screens may be shown on phones and the screen is not covered.
