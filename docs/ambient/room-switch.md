---
updated: 2026-12-22
related: [atmospheres.md, pieces.md, presence.md]
---
# The ambient scene

Leave something good on the wall when no show runs, and say when it plays.

A room that is always on needs something on the wall when no show runs. That is the ambient
scene: a clock on the round lamp, a slow look on the doors. Its card, **Ambient scene**, is in
the **Ambient** workspace's left rail (*Between shows*); Perform keeps a folded **Room ambient**
section above the controllers.

## The switch

**One switch.** The top of the Ambient workspace has the room's one switch: *On Now* (on the
wall now, until switched or a GO), *Auto Between Shows* (it comes by itself whenever the
room is quiet while live) and *Off* (it stays away until asked for, and the wall shows the
show's picture). Plain-sentence [Automations](automations.md) sit beside the scene so you can
try and keep rules such as turning on the evening scene at sunset.

**The next evening.** **Put last night's show back on the wall** on the welcome page brings the
scene back up when it was on last night, and leaves it away when it was off, without going live
(see [The next evening](after-a-restart.md#the-next-evening)).

## When it plays

With the switch on *Auto Between Shows* and lumap live, the scene fades in
once the room has been quiet for *Comes back after* seconds (20 at first). GO takes it away
within a second and the show plays; when the cue list has run out, or was stopped, the wait
starts again. A list stepped by hand keeps the room until its last cue. Going live with
the scene switched on brings it up at once. Blackout is black, always. A scan, a check or a
test pattern borrows the wall and gives it back as it was: the scene is there again at once. A
calibration overlay, which only shows while you edit, sends the scene away while it is up.

### Black, not the last show

While the room is the scene's, the show's last picture never comes back by itself. With no piece
for this hour, every piece hidden or *Ambient brightness* at 0, the wall is dark, and the card
says why. *Off* brings the show's picture back; to keep that picture as a background, add it to
the scene with **Use what is on the wall**.

## Quiet hours

Between 23:00 and 7:00 nothing bright and nothing loud comes by itself, so a doorbell rule or a
photo sent from a phone does not light a dark bedroom white. **Quiet hours** is on in every show,
also in one you made before there were any. The switch and its two times, *Quiet from* and
*Quiet to*, are on the **Evening wind-down** card in the Ambient workspace.

| What comes | In the quiet hours |
|---|---|
| A rule's flash, a notification, the companion's card, something cast to the wall | Held to about the brightness the wall already has, and never over it. On a black wall it is a faint glow |
| A controller's or a lamp's flash | Dim, and steady instead of blinking |
| Sounds, a controller's buzz, the companion's voice | Off. The companion answers in writing |
| The check that lights the wall white | Waits until the hours are over |
| A safety alert | As it is, unless you blacked the wall out |

- **It says so.** The line under the room's switch says until when it is quiet, and what was held last. The
  thing itself says so too: a rule's line in Automations ends with "held to a glow: quiet until
  7:00", and so does the status line after a cast.
- **Lift it for tonight**, beside that line, brings everything back until the hours end; the next
  night is quiet again. **Quiet again** takes it back. From a controller or a phone it is
  `/ambient/quiet`, 0 to lift it and 1 to keep it.
- **In the morning it says what you missed.** The line gives the number, and **Got it** clears it; see
  [What you missed](notifications.md#what-you-missed).
- **One thing may come as it is.** *Let through* offers the doorbell and whatever else your rules and
  outside calls listen for.
- **Safety alerts are never held.** They are the sources you list in *Safety alert sources* under **Focus / Do Not Disturb**.
  Nothing is one until you list it, not even a message that says "fire".
- **A show has the room.** Nothing is held while one runs, while a game is played, or while the scene
  stays on after you pressed *On Now* during the hours. A scene left on since the evening does not count, or the bedroom would never be quiet.
- **A sleeping room is quiet.** That is at any hour, also at noon. A safety alert, or the one thing you let
  through, wakes it.
- In the morning the light comes back over a minute. A countdown you set still rings, and a sound
  that already plays all the time, such as rain, plays on: the evening wind-down makes that softer.

The two times go by the clock on the wall, over midnight and when the clocks change. While lumap does
not know the local time, no hours are kept, and the line says so.

## If the projector is knocked

lumap never lights your room white by itself unless you ask for it. Tick *Check that the
projector has not moved* under **Timing, style & daylight** (`/ambient/check_position`) and,
about every ten minutes, it lights the whole wall white and then black for a few seconds while
the camera looks whether the picture still lands where it was scanned.

It waits while the wall is blacked out, while the room rests or is dark, between 23:00 and 5:00,
in the [quiet hours](#quiet-hours) (also when you lifted them), and while the scene draws nothing. The line under the tick says why, and when the next check
comes if the hour is what it waits for. A slide of up to 20 pixels is put right by itself; a bigger one
asks you to **Re-fit**, **Redesign** or **Ignore**.

Somebody sitting in the light, or a cat, moves nothing. When something is in the light three
checks in a row, lumap asks: **Scan again** fits your pieces to the room as it is now, **It stays
there** leaves them and stops the checks of that projector until its next scan.

## By hand, and while live

- **By hand.** *On Now* (the `A` key, the phone remote's Ambient button, `/ambient/on`)
  shows it, while editing too, to see it on the wall; *Auto Between Shows* or *Off* sends it
  away.
  `/ambient/hold 1` keeps it off until `/ambient/hold 0`.
- **Its own brightness.** *Ambient brightness* is the scene's level; the show's master and
  the cues do not touch it, so a show that ends dark still hands over to a lit room.
- **While live.** Everything on the card works in show mode, and is written into the show
  file a couple of seconds after the last change: the room does not have to stop to get a
  clock, and a restart brings the scene back as it was left.

## Who is in the room

*Presence* (*Wake on camera motion*) rests the scene to a dim clock,
darkens an empty room and greets whoever walks in; a change by hand is a *Manual override*
that ends by itself (at the next part of the day, after 2 hours, or when you press *Resume Auto*). See [Presence and the manual override](presence.md).

## Kept in the room

The scene is the room's, not only the show's: it is kept on this computer whenever it changes -
along with your **Follower screens**, **Evening wind-down** settings, **Grab & move in the room**
preferences, and **Memory Pins** - so a new show, a show of the same room opened without a scene
of its own, and the next start of lumap all take them back with the projector they live on.

### One scene for each room

The bedroom and the living room each keep their own. A room's scene is in a folder of its own
beside the settings (`rooms/<room>/ambient-room.toml`), a saved show names the room it was saved
in, and the scene only carries between shows of the same room.

- **Carrying lumap to another room.** Choose **Menu > This is a new room...** and give the room
  a name. lumap starts an empty show there and says *Living room starts empty. My room keeps its
  scene.* Nothing of the room you left comes along, and nothing you do in the new room changes
  the file of the old one. The Menu shows which room you are in (*Room: Living room*). The room
  does not change during a live show: stop the show first.
- **Coming back.** Open a show you saved in the first room. lumap says *This show is in My room.
  Its own ambient scene is back.* and goes on with that room's scene.
- **New show** and **New show, keep the projectors** stay in the room you are in.
- **Opening a show never changes it behind your back.** When a show without a scene of its own
  takes its room's scene in, lumap marks the show as unsaved and the status line says so:
  *My room's ambient scene was added to this show, which now has unsaved changes.* The file is
  not touched until you save.
- **A friend's show**, or one from your other computer, names a room this computer does not know.
  lumap says so, chooses no room, and keeps changes to the show's ambient scene in the show only:
  none of your rooms is touched. To give it a room here, choose **Menu > Put this show in My
  room** (the Menu has one line for each of your rooms). Undo takes the choice back.
- **A show from before rooms** names no room. With only one room it joins that one. Once there
  are several it may be another room's, so lumap says *This show names no room yet* and keeps
  the changes to its ambient scene out of every room's file until you save it. Saving puts it in
  the room you are in. Before you carry lumap to another room, open and save the older shows of
  the first room there, so they keep to it.

The first room is called *My room*. If you used lumap before rooms, the scene it kept
(`ambient-room.toml` beside the settings) became that room the first time the new lumap started;
the old file is kept beside the settings as `ambient-room.before-rooms.toml` and never deleted.
An older lumap started after that finds no room file, so it begins with an empty room. If it
writes one, the next start of the new lumap leaves your rooms as they are, puts that file aside as
`ambient-room.before-rooms-2.toml` and says so.

## Room behaviors

Under **Pieces on your wall**, the **Room behaviors** cards stay one compact line while turned off
and expand when active:

- **Wake on camera motion (Presence).** Rests, darkens, and greets as people come and go.
- **Follower screens (`Add Follower`).** Named logical slots (primary screen, AI Companion) that
  glide between walls over a `300-500 ms` crossfade as you move, snap to *Desk*, *Kitchen*, or
  *Bed* zone layouts under *Follower fine tuning*, and lock in place with **Pinned here**
  (`/ambient/follower/pin`).
- **Grab & move in the room (`/ambient/grab`).** Opt-in spatial rearrange mode: hold a **Hand
  pinch** (`180 ms` dwell), point and hold trigger with a **Controller gyro pointer**, or cycle
  items with `L1`/`R1` and hop walls with the left stick / D-pad (**Cross / A** drops, **Circle / B**
  cancels). Magnetic edge hysteresis prevents boundary flicker, triggers light haptic ticks and
  optional sound feedback, and pauses automatically during live Cue shows and wall games.
- **Evening wind-down (`/ambient/night`).** Shifts every wall to warm amber and caps peak
  white glare (*Max brightness ceiling*) immediately or on a schedule, settling into sleep blackout
  (with an optional soft floor sliver) after sustained stillness.
- **Focus / Do Not Disturb (`/ambient/focus`).** Freezes non-pinned follower screens, softens
  casual wall notifications into a quiet corner dot (*Calm corner alert* -- dismiss with **Clear quiet alert**),
  and mutes automatic companion TTS or piece chimes while letting safety alerts through: only those from
  a source listed in *Safety alert sources*, never because of their words (see [Notifications](notifications.md)).
- **Saved room Atmospheres & spatial sound (`ambient-room.toml`).** Capture any room layout via
  *Save room as Atmosphere* (for example, *Work mode* or *Movie night*) and recall it over a
  `400 ms` crossfade, paired with surface-anchored **Piece audio & chimes** (tick/tock clocks, minute
  detents, 1-12 counting hour strikes or quarter bells with subtle visual chime pulses, quiet hours,
  and timer/memory-pin completion tones), **Interaction sound packs** for grab/drop/snap/menus, and
  velocity-reactive **Gyro pointer audio** (*Play test sweep (L -> R)*). Spatial wall placement
  requires stereo speakers (left <-> right) or surround speakers (around the room); on a single mono
  speaker all cues still play centered.
- **Wall controls & menus.** Open radial/list **Spatial menus** on pins, clocks, followers, and walls
  via controller stick/buttons, gyro beam, or hand dwell/pinch, and place interactive **Wall Buttons**
  (for bedroom/doorway lights, wind-down, cues, or follower pins) with anti-bounce cooldowns.

Live toggles for **Evening wind-down**, **Focus / Do Not Disturb**, **Grab & move in the room**, and
**Following / Pinned here** also appear in Perform's **Room ambient** card and the **LIVE LOCK** console.
