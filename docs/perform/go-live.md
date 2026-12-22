---
updated: 2026-12-22
related: [when-something-fails.md, console.md, music.md, ../reference/troubleshooting.md, ../developers/film-kit.md]
---
# Go live

Check the show, lock the editor and open the projectors.

## The check and show mode

**Go live** in the top bar checks the show first ("N of M checks ready", scrollable): projectors on their displays, content on every surface, ffmpeg when there is video, the show saved, cues to fade between, the music's files and player when the show has songs, and - for a scanned show - a white/black camera check, started by opening this sheet and never by opening a show, that confirms no projector moved since its scan (offering *Check position* or *Re-align*; in bright daylight, or with somebody in the light, it says that it cannot tell and holds nothing up), listing heaviest sources if FPS drops. Camera scans, checks, and recordings also wait patiently with a clear *"wake the phone and open its camera app"* prompt until a sleeping camera sends its first real picture. Each line ticks or offers a one-click fix; *Go live anyway* is always there. The check also says when blackout is on, the master is at 0, a picture or film a surface shows is missing on the disk or cannot be shown, the ambient sound has no player, OSC would not listen, MIDI is mapped but not connected, Eco is on, one of several cameras sends no picture, or lumap is drawing without a graphics card (the status bar then says *No graphics card*; update or reinstall the graphics driver and start lumap again). `F10` opens the same check and, pressed again, goes live; `lumap show project.lumap.toml` starts live. Editing is locked, every enabled output opens where it is placed (a projector switched off during the show, by a cue or `/output/<id>/enabled 0`, keeps its window open and goes black until it is switched on again; one that is off when the show goes live but has a display to itself opens black too, so a cue or `/output/<id>/enabled 1` lights it later, while one that is off and on no display, or on a display that a projector that is on or the editor's own window uses, gets no window, so no black window ever covers the live picture or your screen, and the status line says that it stays dark for the whole show), OSC/MIDI/remote stay live, overlays are hidden, the ring that follows a hand is hidden too (unless you turned on *Show the ring in a live show* in [*Try your hands*](../interactive/hands.md#try-your-hands)), a test pattern left up is taken down, and edits not saved yet are kept as a draft. Going live does not change the screen: the Perform console stays, under a **LIVE LOCK** bar. Its safety bus keeps **GO** (with an optional *GO guard* that ignores a doubled press), **Back**, **Stop all**, the countdown with **Cancel countdown** and *GO NOW*, the fade bar, **Blackout**, **Master**, **Music level** and the VU meter (it meters what plays through lumap's own mixer, songs and ambient sound alike; the music level, the mute and a pause reach a song while it plays. Only when the mixer cannot open a sound output do songs fall back to one ffplay each, with no meter, a level that changes from the next song and a mute that has to stop the song); under it are a live monitor of every projector, the health of camera, MIDI, OSC, remote, sound and power, and what a controller last sent (the last MIDI message and the last change), so a fader that is moved is seen to arrive. The cue list stays on the left (GO a cue; storing and editing wait for the unlock), **Record show** and **Wall Sim** on the LIVE LOCK bar, **Ambient & sound**, the playlist, the **Setlist** and the collapsible **Phone remote** QR on the right, an Escape countdown banner on first `Escape`, and a two-tap **Unlock editor** button for touchscreens. Keyboard controls remain `Space` (GO), `B` (blackout), `A` (ambient), `M` (mute all sound), `R` (record), `?`, `Ctrl+S`, and double-`Escape` (`F10`, `Ctrl+K` and undo wait for the unlock, except that `Ctrl+Z` brings back paint that was just wiped) (or two taps on **Unlock editor**) to unlock. The window's own X opens an **"A show is running"** confirmation offering **Stop show & close**, **Keep running**, and **Don't ask again while a show is running** (which turns on **Settings -> Live shows -> Allow closing while a show is running**). Pressing X again within three seconds still exits right away; unsaved changes are prompted afterwards either way.

## In short

**Go live** (or `F10`) opens *Before you go live*: one line per thing the show needs, each ticked
or with a button that fixes it, some of which take you to the workspace where the fix is. When all
are ticked the button is *Go live now*; otherwise it is *Go live anyway* (the lines are advice).
*Not yet* closes it. With the check open, `F10` again goes live. What it checks is above.

Going live opens every projector that is on in the show and turns Perform into the live console,
under a **LIVE LOCK** bar with the show's name (and *Eco* or *Pad low* when power saving is on).

What stays live:

- the safety bus: GO, Back, Stop all, the countdown, Blackout, Master and Music level;
- the cue list on the left: each cue's *GO* works, but *Locked while live: GO a cue here.
  Storing and editing wait for the unlock.*;
- the right-hand console: *Ambient & sound* with *Ambient level*, the *Playlist* of songs (read
  only), the *Setlist*, and *Phone remote* (its address, PIN and QR code, or *Start remote*);
- **Big moments** in that console, when a room effect on the wall has one: a button each
  ([Big moment now](../design/room-effects.md#big-moment-now));
- **Record show** (`R`, twice to stop) and **Wall Sim** on the lock bar;
- the keys `Space`, `B`, `A`, `M`, `R`, `E`, `?`, `Ctrl+Z`, `Ctrl+S` and `Ctrl+Shift+M`. *Keys* at
  the bottom of the screen lists what each does, and *Save show* beside it saves the show.

`M` mutes everything lumap plays: the music, the ambient sound, the room's and a game's sounds and
the companion's voice. `M` again brings the sound back. *Mute sound* on the safety bus does the same.
The mute is not saved in the show and ends with it. If a song was playing under it, that song stops when
you leave the show, so the room stays silent until you GO a cue or press *Play music*. A film taken
while the sound is muted still gets the show's music: `M` is for the room, the film is of the show. What a rule has the companion say for a
[safety alert](../ambient/notifications.md#safety-alerts-and-private-notifications) is still heard, and
any other line it is given under the mute is dropped, not said later. **Blackout** makes the wall dark
and leaves the music playing; *Stop all* silences it. `R` records the show, also while a game runs: it does not
restart the game during a show.

If a film, a picture or a Spout sender stops while the show is live, the wall does not say it: the
surface keeps its last picture, or shows nothing if it had none. The console tells you instead,
with a message that stays until you close it and *No picture: ...* in the status line, each with
the reason. lumap tries again by itself and the status line says when the picture can be shown
again. The show does not stop to wait for it. See
[Content that cannot be shown](../design/media.md#content-that-cannot-be-shown).

In a live show `B` always turns the wall black and `B` again brings the light back, whatever is on
the laptop's screen: a question, the list of keys, an error, a box you are typing a number in. The
question stays open and is not answered. `Space` is GO there too, unless a box or a button has the
keyboard: click away from it first. A key held down counts once, so a held `B` cannot flash the
wall. Only if something else lifts the blackout while `B` is held, or `B` is still held a second and a half after it brought the light back, does the wall go dark again. `B` darkens at once, always; for 0.3 seconds after the wall went dark it does not bring the
light back, so a key that bounces ends dark. If you let go of `B` in another program, the next `B`
may not bring the light back: press it once more, or use *End blackout*. The button, a phone, OSC and MIDI do not wait. The keys
need a lumap window in front: click one first if another program, or a window for choosing a file,
is over it.

What is locked: everything else. The *GO guard* says *Locked while the show is live*, the health
pills are no longer buttons, the Layers tab, the Show and Control tabs and the workspaces are
gone, and `Ctrl+K`, `F10`, the number keys, Undo, Open, New and Save as do nothing. Only paint that was wiped comes back, with `Ctrl+Z` or
*Bring the paint back* on the bar. The middle
of the screen shows every projector's picture, large; if none is on it says *No projector is on*.

**Unlock editor**: press `Escape` twice within two seconds (the bar says *Press Escape again
within 2s to unlock the editor* after the first), or tap *Unlock editor* and then *Tap again to
unlock editor*. The projectors stay open and the show keeps playing; you are back in the
workspace you went live from.

## A film made in another program

A film animated in Blender or cut in a video editor for this room goes live like any other
content. Export the room with **Export Film & Story Kit...**, make the film against its mattes and
backdrop, then bring it back with **Import Creator Film / Folder...**: each surface gets its own
render, or its part of one master file, in one undo step, and a `markers.json` becomes cues. The
check above then finds the films like any other. See [The film kit](../developers/film-kit.md).

## The displays stay on

While a projector window is open, in show mode or not, lumap holds the computer's displays on:
a show that runs on cues, OSC, MIDI or the phone remote is not blacked out when the system's
"turn off the display" minutes run out, and the computer does not lock itself in the middle of
it. The hold ends when the last projector window closes. This works on Windows and macOS; on
Linux turn screen blanking off yourself for the show. A lock that a company policy forces after
a fixed time is not lumap's to prevent.

## If the computer sleeps

A lid closed by mistake does not run the show without you. While the computer sleeps, or
something holds lumap up for more than two seconds, the show stands still. When lumap draws again
the show goes on from where it was: the look, the film, the fade, the song, the cue that follows by
itself and any countdown. The status line says for how long nothing was drawn. If a song played on
through such a hold-up, the show goes on where the song is.

What belongs to a time of day keeps to the clock: clocks on the wall, quiet hours, the parts of the
day, timed rules and *for 10 minutes* in a rule. A computer screen shown on the wall is covered when
the computer wakes; uncover it when you want it seen.

To move on, press **GO**, or drag the bar of the running show to where it should be.

## Show clock and buffer wait

In live shows with a soundtrack, audio is the authoritative clock for cues and surface videos
(see [Music](music.md)). Under **Audio and video sync** on the Music card, choose **Keep audio and video locked (wait on buffer)** (default) to
hold both sides smoothly if either stalls (with a `12 ms` micro-fade pause and an `8 s` safety
timeout), or **Never pause audio (live DJ)** to keep music playing while a stalled video catches
up and re-seeks.
