# Ambient: between shows

Part of the [lumap manual](manual.md), chapter 6, Show mode.

- **Solar day parts.** Under *Ambient*, *Day parts* can stay on *Fixed hours* or switch to
  *Follow real sun* (NOAA calculation from latitude/longitude or a timezone guess) so Dawn,
  Golden hour, Dusk and Night move with today's real sunrise and sunset.

A room that is always on needs something on the wall when no show runs. That is the ambient
scene: a clock on the round lamp, a slow look on the doors. Its card, **Ambient scene**, is in
the **Ambient** workspace's left rail (*Between shows*); Perform keeps a folded **Room ambient**
section above the controllers.

- **Pieces sit on mapped surfaces.** *Add to ambient* puts one piece (a clock with hands or
  digits, a look, any content of the show) on a surface. The piece borrows that surface's
  shape, cut-outs and level, so re-mapping the surface moves its piece with it. Adding or
  removing a piece never touches the others. *Use what is on the wall* makes a piece of
  every surface that is lit now.
- **The clock.** Its settings are in the content inspector: hands or digits, seconds, 12 or
  24 hours, its colour, a *Clock glow* (a soft halo round the strokes, like a lit sign) and
  *Wide digits*, which draws the digits three times as wide as tall so they fill a shelf or
  the dark space under a counter instead of sitting small in a square (the Digits, Pulse,
  Split flap and Bauhaus faces; a 12-hour 9:41 sits in the middle). In a bright room every face drops its faint
  marks (minor ticks and dots, the seconds digits) and thickens the rest. Put a clock where the
  projector is in focus and the surface is dark: that is where it can be read.
- **Two modern faces.** *Orbit* is a dial of hour dots and two hands, with the minute counting
  down round the rim as a ring of dots that a bright one eats, one a second; the whole ring
  comes back when the minute turns. *Pulse* is hours and minutes in large digits with a colon
  that ticks and tocks (both dots swell every ten seconds) and a row of twelve dots under it
  that goes out five seconds at a time. Neither shows seconds as numbers, so they read from
  across the room. They are square: give them a square place.
- **Four art faces.** *Words* is a word clock: eleven letters by ten with the words of the time
  lit (IT IS TEN PAST NINE) to the five minutes, the other letters faint, and a dot in a corner
  for each minute past; it reads to the minute, so it has no seconds. *Split flap* puts the
  hours and minutes (and the seconds, on a third tile) on big dim tiles with a hinge across
  each, and a tile flips over in under a fifth of a second when its number changes. *Sun
  horizon* lays the day along a horizon: today's arc of daylight from sunrise to sunset (worked
  out offline for the place under *Day parts*, or guessed from the time zone), taller and wider
  in summer, the sun riding it by day and the moon a ring on the faint dip below by night, with
  sunrise, sunset and the time written. *Bauhaus* is a Swiss poster: an oversized hour, a
  hairline cross through a dial, a quarter-circle wedge that turns with the hour, a bar for the
  minute and a thin sweep for the seconds. Split flap and Bauhaus can go wide; Words and Sun
  horizon stay square. In a bright room the word clock's faint letters, the night dip and the
  twilight ticks, the tiles' dim card (only its edge stays) and the seconds sweep are left out.
  Every clock setting is live: `/source/<id>/face` (a name such as `split_flip`, or the place in
  the menu from 0), `seconds`, `hours24`, `wide`, `glow` and `color/r|g|b|a`, from OSC, MIDI or a
  cue. A clock held still with `LUMAP_CLOCK_TIME` also holds its date at the March equinox.
- **Style packs.** A style pack restyles the clocks, both notification panels (the banner and
  the glow), device status, now playing (unless it shows album art) and every widget but the
  photo frame, wherever they are shown; looks, pictures and films keep their own colours. The
  packs: *Minimal*, *Neon*, *Retro
  LCD*, *Organic*, *Ink on paper*, *Gallery*, and three more. *Horology* is champagne figures
  and burnished brass on black, a watchmaker's dial; *Cinema* is warm tungsten with no blue in
  it and no glow, for a dark room with a film on; *Synthwave* is ice-white with ultraviolet and
  magenta-amber bloom. Every pack keeps its light well apart from the scanned wall colour, dark
  wall or pale.
- **One switch.** The top of the Ambient workspace has the room's one switch: *On Now* (on the
  wall now, until switched or a GO), *Auto Between Shows* (it comes by itself whenever the
  room is quiet while live) and *Off* (it stays away until asked for, and the wall shows the
  show's picture).
- **Atmospheres.** *Warm room*, *Desk focus*, *Calm night* and *Rainy day* are whole scenes in
  one click: a look behind everything (a *Backdrop*, which clears behind clocks and panels),
  a few widgets (a clock, what is playing, the room's devices), a style pack, the room lamp
  held at the atmosphere's shade, and a built-in sound (a fire, rain on the window, a night
  garden, a focus hum) that lumap makes itself, with no file to find. On a room mapped as one
  surface the widgets each get their own part of it, never overlapping, placed where the
  projector is sharp (from its scan); with more surfaces they go onto the others. An
  atmosphere replaces the scene as one undo step and works live, from the LIVE LOCK console
  and Perform's *Room ambient* too, with the scene's *Ambient theme* and brightness. Every
  atmosphere is also in the command palette (`Ctrl+K`, *Ambient preset: ...*).
- **Living-room suites.** Five more atmospheres move with the room:
  - *Sunlit loft*: *Sun shafts* from sunrise to sunset and *Solar nebula* through the night
    (two backdrops kept by the parts of the day, morning to golden hour and dusk to dawn; the
    loft turns the scene's schedule to *Follow real sun*, so they move with each day's sunrise
    and sunset), a *Sun horizon* clock and the *Day agenda*, the *Gallery* style, the room lamp
    following the time of day, and *Morning wind* (a breeze that gusts and settles, and birds
    now and then).
  - *Vinyl listening room*: *Ink flow* behind a turning *Vinyl platter* (*Audio scope*), the
    *Kinetic lyrics* and a clock with hands, the *Horology* style, and the lamp's *Music glow*:
    it swells with the music lumap plays, smoothed so it never moves faster than three times a
    second, and keeps a low ember in a quiet room. It has no sound of its own, so the record
    plays alone.
  - *Breath and sanctuary*: a dim *Solar nebula* behind a *Words* clock and a *Breath pacer*
    (coherent, 5.5 s in and 5.5 s out), the *Organic* style, the lamp's *Paced breath*
    breathing with the pacer, with *Feel each breath* on (a faint swell of the controller's
    heavy motor at each turn, only while the ambient scene has the lamp;
    `/lightbar/breath_rumble`), and *Tanpura drone* (four strings plucked in turn, ringing into
    each other).
  - *Studio telemetry*: dim *Topo contours* behind a *Bauhaus* clock, the *System HUD* and the
    *Status tiles*, the *Synthwave* style, a cool steady desk lamp and the focus hum.
  - *Fireside and seasons*: *Hearth embers* with the season drifting over them as a layer
    (*Cherry blossoms* in spring, *Sky lanterns* in summer and autumn, *Frost crystal* in
    winter, the other way round south of the equator by the room's location), a *Split flap*
    clock, the *Habit grid* and what is playing, the *Cinema* style, a candle-flicker lamp and
    the fire.

  An atmosphere sets the room lamp's ambient shade, how it follows the day and its effect
  (the first four hold their shade steady), so choosing one after another leaves no effect of
  the last behind. The controller can also be sent the gentle rumbles by name over OSC:
  `/game/rumble breath_in`, `breath_out` and `milestone` (two soft taps).

  The lamp's *Paced breath* follows the *Breath pacer* on the wall when there is one (in an
  ambient piece or on a surface): its rhythm (box, 4-7-8 or coherent) and its clock, so the
  petal, the lamp and the breath rumble turn together; with no pacer on the wall it keeps its
  own 5.5 s in and 5.5 s out. A *Status tiles* badge that turns to something that needs eyes
  (open, alert, leak, offline and the like) flashes the room lamp once, briefly, never during
  a blackout and never over a notification already flashing.
- **The room canvas.** Under the switch is the room as one projector sees it, its surfaces
  outlined and the pieces on them. A click picks the piece under it, never the show's surface
  beneath (on the main canvas too, while the Ambient workspace is open). Drag a picked piece
  that keeps to a part of its surface to move it. Drag a chip onto the room: a clock or a bar
  becomes a new piece in a free, sharp part of the surface it lands on; a look replaces what
  the piece there shows; a sound is given to the piece there. A click on a chip drops it in
  the middle of the picked piece's surface. Right-click a piece, on the canvas or on its card
  under *Pieces on your wall*, for *Preview piece now* (the scene on the wall, the piece
  picked), *Edit piece...* (it opens in the inspector), *Duplicate piece*, *Turn piece off* (or
  on) and *Remove from ambient*, one undo step each. Right-click a Controller Lamp tile of the
  Room Lamp for shade presets (*Warm 2700K*, *Cool Daylight*, *Neon Cyan*), *Sync with scene*
  (Follow Show again), *Test rumble + flash* and *Extinguish* (Lamp Off).
- **The piece inspector.** The picked piece opens under the canvas: *Piece visible*, *Piece
  backdrop*, *Piece blend*, *Bring forward* and *Send back* (its place in the stack), *Whole
  surface* for a piece in a part of one, *Piece sound* (silent, a built-in sound, or its own
  file), a strip of the 24 hours where several parts of the day are picked at once (*All day*
  clears them), and its *Layers*: looks over it, each shown or hidden, with its own strength,
  blend and place.
- **Kept in the room.** The scene is the room's, not only the show's: it is kept beside the
  settings (`ambient-room.toml`) whenever it changes, and a new show, a show opened without a
  scene of its own and the next start of lumap all take it back, with the projector it is on.
- **When it plays.** With the switch on *Auto Between Shows* and lumap live, the scene fades in
  once the room has been quiet for *Comes back after* seconds (20 at first). GO takes it away
  within a second and the show plays; when the cue list has run out, or was stopped, the wait
  starts again. A list stepped by hand keeps the room until its last cue. Going live with
  the scene switched on brings it up at once. Blackout is black, always. A scan, a check or a
  test pattern borrows the wall and gives it back as it was: the scene is there again at once.
  A calibration overlay, which only shows while you edit, sends the scene away while it is up.
- **By the time of day.** Each piece has a choice beside it: *All day*, or one of eight parts
  of the day: *Dawn* (5 to 7), *Morning* (7 to 10), *Midday* (10 to 13), *Afternoon* (13 to
  16), *Golden hour* (16 to 18), *Dusk* (18 to 20), *Evening* (20 to 23) and *Night* (23 to 5).
  A daylit room needs bolder, brighter pictures than the same room at dusk or after dark, so
  put one for each on a surface and the clock picks; the swap happens on the hour, at once. A
  part of the day with no piece of its own shows only the pieces marked *All day*, such as a
  clock; with none of those either, the wall fades to black until the next part of the day that
  has one. Any other hours can be written in the show file (`hours = { from = 6.5, until = 9.0 }`
  on the piece; `until` may be past midnight).
- **Looking at another hour.** *Preview an hour* under **Timing, style & daylight** draws the
  scene as it is at any hour in the picture on your screen. The wall, the automations and the room
  lamp keep the real time.
- **Its clock.** The scene, the automations, the lamp and the sun read one clock, the computer's,
  and follow summer time the moment it changes. For a second or two after a start, while lumap asks
  the computer for its time zone, a scene with parts of the day stays dark rather than show the
  wrong ones. If the computer does not say, the card tells you that lumap does not know the local
  time and it goes by the last offset it was told.
- **Black, not the last show.** While the room is the scene's, the show's last picture never
  comes back by itself. With no piece for this hour, every piece hidden or *Ambient brightness* at
  0, the wall is dark, and the card says why. *Off* brings the show's picture back; to keep that
  picture as a background, add it to the scene with **Use what is on the wall**.
- **Who is in the room.** *Presence* (*Wake on camera motion*) rests the scene to a dim clock,
  darkens an empty room and greets whoever walks in; a change by hand is a *Manual override*
  until *Resume Auto*. See [Presence and the manual override](presence.md).
- **If the projector is knocked.** lumap never lights your room white by itself unless you ask
  for it. Tick *Check that the projector has not moved* under **Timing, style & daylight**
  (`/ambient/check_position`) and, about every ten minutes, it lights the whole wall white and
  then black for a few seconds while the camera looks whether the picture still lands where it was
  scanned. It waits while the wall is blacked out, while the room rests or is dark, between 23:00
  and 5:00, and while the scene draws nothing. A slide of up to 20 pixels is put right by itself; a
  bigger one asks you to **Re-fit**, **Redesign** or **Ignore**. Somebody sitting in the light, or
  a cat, moves nothing. When something is in the light three checks in a row, lumap asks: **Scan
  again** fits your pieces to the room as it is now, **It stays there** leaves them and stops the
  checks of that projector until its next scan.
- **By hand.** *On Now* (the `A` key, the phone remote's Ambient button, `/ambient/on`)
  shows it, while editing too, to see it on the wall; *Auto Between Shows* or *Off* sends it
  away.
  `/ambient/hold 1` keeps it off until `/ambient/hold 0`.
- **Its own brightness.** *Ambient brightness* is the scene's level; the show's master and
  the cues do not touch it, so a show that ends dark still hands over to a lit room.
- **While live.** Everything on the card works in show mode, and is written into the show
  file a couple of seconds after the last change: the room does not have to stop to get a
  clock, and a restart brings the scene back as it was left.
- **Sound.** A piece can make a sound (birdsong on the window light, a pet's footsteps, rain on
  the hallway). It is heard from where the piece is: more in the left speaker for a piece on
  the left, and quieter and duller the farther away it is, so a bird down the hallway sounds
  far off. A sound can follow a track (where a character is at each moment of its film), so it
  moves with what is seen and goes muffled while the character is behind a door. Sounds play
  while the scene is up and stop when a show takes over. *Ambient sound* in the top bar and on
  the show-mode screen (the `M` key, `/ambient/sound`) mutes or hears them all at once;
  *Ambient sound level* sets how loud. In the Ambient workspace, each piece has a
  **Customize** button that opens a drawer under it: its own style (*Piece style*), whether it
  is a *Backdrop* that dims behind clocks and banners, and its sound (pick an audio file, set
  the piece's level and near-to-far distance (`depth`), attach or clear a spatial JSON track,
  and preview the sound once). **Settings** beside it shows what the piece shows in the panel
  on the right; *Back to Ambient* there returns to the room lamp. The phone remote also surfaces ambient sound mute and level controls whenever pieces have
  sound. Each sound is made ready once with ffmpeg the first time
  it plays (a few seconds), into the computer's temporary folder.
- **Notifications banner.** *Notifications banner* in a piece's content menu (or
  `"content": {"kind": "notifications"}`) shows the computer's own notifications as they
  arrive: each scrolls across its surface in large letters, twice, and the band goes clear
  again. Put it on a flat, wide place people can
  read from the room, such as the tops of the doors, and give `wide` (how many times as wide as tall the place is, 4 when not given) so the letters keep their shape. Only notifications that come after
  the show opened are shown, the words go to the wall and nowhere else, and hiding the piece (or
  taking it out) keeps them off the wall. Windows only for now.
  A notification that carries a picture (a photo or GIF sent through Phone Link, for one) shows
  it at the head of its words, whole and in its own shape, filling most of the band's height
  (*Picture size*, `picture_scale`, 0.92 of the band when not given, `/source/<id>/picture_scale`;
  a very wide picture is fitted, never cropped), travelling with them on every pass; a GIF plays
  as it goes. It is shown in its own colours, never tinted, held under *Picture brightness*
  (`image_peak`, 0.6 when not given, live as `/source/<id>/image_peak`) so a white photo cannot
  light the room: the cap scales the picture's OKLab colour evenly, so hues and saturation stay
  as they are, and a gentle contrast lift helps it read on a grey wall. It fades in and out with
  the words. A picture that is still arriving is waited for a few seconds, and the notification
  comes with it. Untick *Show notification pictures* (`images = false`, `/source/<id>/images`)
  to keep pictures off the wall and show the words alone.

  *Banner style* (`style`, `/source/<id>/style`) is `rich` when not given: a small spark and a
  pulsing dot (the new-badge, gone after the first pass) lead the line, then the app's name in
  small capitals inside a rounded outline in the app's colour, the title in bold with an
  underline in the same colour, a small dot, and the rest in regular weight, all on a faint
  plate of that colour (about a tenth of full light, its ends feathered) so the words read on a
  grey wall. A slow glint passes over the letters once a pass. Every app has its own colour, the
  same every time, from its name (*A colour for each app*, `app_colours`, on when not given,
  `/source/<id>/app_colours`; off, every app is amber); with a framed picture the words take
  the frame's colours instead. *Banner entrance* (`entrance`, `/source/<id>/entrance`) is how
  a new notification comes in on its first pass, all over in under a second: `sweep` (the
  default, a soft bar of light runs along the band and leaves the words behind it), `rise` (the
  letters rise into place one after another) or `none`; the underline draws itself as it comes.
  *Backing plate behind the words* (`plate`, on when not given, `/source/<id>/plate`) turns the
  plate off. `plain` is the banner's first look: one line in one weight, the app's name in amber.
  Nothing is ever brighter than the words' colour, and the bright lights (the spark and the
  dot) are a few hundred pixels of the band. No dash is ever drawn: a dash in a notification
  becomes the banner's dot (a pause) or a hyphen (a range such as 10-12).

  *Frame notification pictures* (`frame`, on when not given, `/source/<id>/frame`) puts the
  picture in a dark mat and a thin frame with a soft glow that fades into the wall, the mat 8 %
  and the frame 4 % of the picture's short side, the mat's bottom a quarter heavier, as framers
  do. The frame's colour comes from the picture. lumap finds the picture's five main colours
  (k-means in OKLab, a perceptual colour space, vivid areas counting a little more) and takes
  its accent: the most colourful one that covers a fair share of it. *Frame colour*
  (`frame_harmony`, `/source/<id>/frame_harmony`) turns that hue round the colour wheel:
  `complementary` (opposite), `analogous` (30 degrees along), `split` (150 degrees, beside the
  opposite), or `auto` (the default), which answers a grey or one-colour picture with its
  complement and calms a busy, saturated one with a neighbour, and uses split between them. A
  grey picture's hue comes from the letters' colour, else the app name's amber. The frame's
  lightness is then the one nearest a mid-light that stands clearly apart from the picture's
  outer edge and reads against a dark wall, and its colour is kept inside what the projector
  can show by lowering only its strength, never its hue or lightness. The mat is a near-neutral
  dark, tinted toward the accent so the eye goes to the picture. *Words follow the frame colour*
  (`text_follows_frame`, on when not given, `/source/<id>/text_follows_frame`) draws the app's
  name in the frame's colour and the words in a lighter tint of it, so picture, frame and words
  read as one.
- **Notifications glow.** *Notifications glow* (or `"content": {"kind": "notice_glow"}`) is
  the banner's companion for places too far or too soft for words, such as doors seen down a
  hallway. At each notification the whole surface flashes twice, quickly and up to `peak`, 0.42 s
  apart (under three flashes a second), so it is noticed from across the room; then a warm swell
  blooms from the surface's centre and rings ripple out from it; the surface then breathes with a slow heartbeat for exactly as long as the
  banner takes to scroll the words across, and fades out over a second and a half. Another
  notification mid-glow swells again from where the light already is. `peak` caps how bright
  it gets (0.6 when not given, live as `/source/<id>/peak`), `color` is its colour (the
  banner's amber when not given), and `speed`, `passes`, `wide`, `images` and `style` (`/source/<id>/style`)
  must be the banner's so the two keep time (the menu copies them from the show's banner; when
  the show has a notifications banner the glow keeps that banner's time whatever its own say). It is clear while idle.
- **Now playing.** The *Now playing* tile in Design's **Library** (*Widgets*), or *Now playing,
  atelier* (or *minimal*, *neon*, *retro*) in the **Ambient content** list of the Ambient
  workspace (`"content": {"kind": "now_playing", "style": "atelier"}`),
  displays the active track playing on the computer (title, artist, app, album art thumbnail, and
  timeline progress via Windows Media Transport Controls), an animated harmonic spectrum
  visualizer, and the system master speaker volume and mute status (via CoreAudio) under a safe
  `peak` brightness cap (0.75 by default). Every setting (`style`, `show_art`, `show_visualizer`,
  `show_volume`, `show_progress`, `color`, `peak`, `wide`) works live through `/source/<id>/*`
  or the *Settings* button on any ambient piece row.
- **Built-in scenes and optical illusions.** Design's **Library** includes *Scenes*
  (*Astrolabe vault*, *Kyoto rain window*, *Cathedral corridor*, *Kintsugi moon*, *Cove molding*,
  *Water caustics*, *Cartographer compass*, *Abyssal hallway*, *Orbital airlock*,
  *Escher stairwell*, *Bioluminescent jelly*, *Monolith rift*, *Floating Saturn*,
  *Nocturnal alley*, *Tesseract prism*, *Clockmaker workshop*, *Neon subway portal*,
  *Paper-cut forest*, *Ukiyo-e torii storm*, *Cathedral stained glass*, *Lantern attic village*) and *Illusions* (*Cafe wall*, *Barber pole*,
  *Infinite shaft*, *Spinning column*, *Stepping feet*, *Lilac chaser*, *Waterfall drift*),
  bringing fifty-seven ready-to-use looks out of the box alongside click-or-drag *Widgets*.
- **Device status.** *Device status, orb* (or *minimal*, *neon*, *retro*) in a piece's content
  menu, or `"content": {"kind": "device_status", "style": "neon"}`, is a live panel of the
  computer's battery, its Wi-Fi and the phone's battery, each with a big number and a small
  label under it. The four styles: *Orb*, a glass orb of liquid at the charge, a beacon whose
  rings light with the signal, and a phone filling up; *Minimal*, clean line icons inside a
  thick ring gauge; *Neon*, glowing tube outlines that flicker as they change; *Retro*,
  pixel-art segments and LCD digits. Each state shows itself: charging flows and pulses up,
  full glows calmly, low (under 20 %) breathes amber, critical (under 8 %) pulses red once a
  second without ever flashing the whole panel, a battery just taken off the charger says
  *unplugged* for a few seconds, strong, fine and weak Wi-Fi light three, two or one ring (weak
  ones stutter), and offline Wi-Fi or a phone that is not linked is dim, crossed through and
  slowly fading in and out. Plugging in sends a spark up into the icon; every other change has
  a short ring of its own. In the inspector: *Status style*, *Status layout* (by the place's
  shape, in a row or in a stack), a tick for each item, *Show status labels*, *Show the network
  name* (off by default: the network's name stays off the wall), a colour of its own (amber and
  red stay for warnings) and *Status brightness* (`peak`, 0.75 when not given). Every one is a
  live address: `/source/<id>/style` (`orb`, `minimal`, `neon`, `retro`, or 0 to 3),
  `show_laptop`, `show_wifi`, `show_phone`, `show_labels`, `show_ssid`, `color` (`#rrggbb`, or
  `auto` for the style's own), `peak`, `layout` (`auto`, `row`, `stack`) and `wide` (the
  place's width over its height, measured when the panel is put on a surface). On Windows the
  battery is read through WMI, the Wi-Fi through `netsh`, and the phone's battery from the card
  Phone Link writes for the Start menu, of which only the battery line is ever read; nothing is
  logged. It is read every 20 seconds on a thread of its own while a panel is shown. Other
  systems show every item as unknown for now.

A clock shows the computer's local time and follows summer time. A piece whose surface or
content was deleted goes with it, in the same undo step.

Wall widgets: *Moon & sun* works out sunrise and sunset for the Ambient scene's location (the
time zone's guess only when none is set). A *Message board* can be rewritten from the phone
remote's Show tab, OSC `/source/<id>/text` or `POST /api/widget/message` with `{"text": ...}`
(and `"source": id` when there are several). The *Weather forecast* card shows what was typed until *Allow internet
fetch (opt-in)* is on and a *Weather place* is typed: then it fetches the forecast for that place
from the free Open-Meteo service every half hour, and says so plainly when it cannot. Two
requests leave the computer: the place's name, as typed, goes to `geocoding-api.open-meteo.com`,
which answers with its latitude and longitude; those, rounded to three decimals (about 100 m),
go to `api.open-meteo.com` for the forecast. Nothing else is sent.

Room and studio widgets, all light on black with nothing drawn behind them and nothing fetched
from the internet. Every widget has a *Widget brightness cap* (OSC `/source/<id>/peak`, 0.05 to
1) for a dark room, and the ones with several looks a *Widget mode* (`/source/<id>/mode`).

- **Audio scope** moves with the music lumap hears (the beat bus): a *Vinyl platter* turning
  with the track's title on its label, a *Radial spectrum*, an *Oscilloscope ribbon* or a pair of
  *VU meters* with peak hold. It draws 24 times a second. While lumap's own player sounds,
  the spectrum and the trace show sixteen frequency bands from 40 Hz to 12 kHz; music from
  other apps has only a level, and they follow its loudness instead.
- **Habit grid** keeps twelve weeks of check-ins with the current and best streak. *Check in
  today* in the inspector, OSC `/source/<id>/checkin` (`YYYY-MM-DD`; a leading `-` takes a day
  back), or `POST /api/widget/habit` with `{}` (today where the show is), `{"date": ...}`,
  `{"undo": true}` or `{"source": id}`.
- **Day agenda** shows today's events on a timeline with a glowing needle at now and *NEXT
  UP*. Type `09:00-10:00 Title` lines, or choose a `.ics` file (repeats, all-day events and
  times in UTC or with a `TZID` are read, a named zone through the file's own `VTIMEZONE`
  block, winter or summer time as on that date; `EXDATE` removes a cancelled repeat).
- **System HUD** shows this computer's CPU, memory, graphics (or the output's frame rate) and
  disk (or temperature) as four arcs with half a minute of history. On Windows it is read every
  two seconds through PowerShell and CIM (the temperature is the warmest ACPI thermal zone,
  which needs no administrator rights; some machines have none), on macOS from `top`,
  `vm_stat`, `sysctl`, `iostat` and `ioreg` (the disk is its throughput as a share of 500 MB/s,
  and there is no temperature), on Linux from `/proc` and `/sys`; the readings stay on the
  machine, and the reading stops 20 seconds after nothing shows the widget.
- **Status tiles** are six badges (`Label: Value`, 3 x 2 or 2 x 3); a value like *Open*,
  *Offline* or *Low* makes its badge's dot glow. Set one with OSC `/source/<id>/tile/<0-5>` or
  `POST /api/widget/tile` `{"tile": 0, "text": "Door: Open"}` (or `"label"` and `"value"`;
  `"source"` for a widget other than the first), from Home Assistant or a shortcut.
- **Breath pacer** opens and closes a flower of light to *Box 4-4-4-4*, *4-7-8* or
  *Coherent 5.5-5.5* (5.5 s in, 5.5 s out) breathing, naming each stage and its seconds. The room lamp's
  *Paced breath* and the breath rumble follow it.
- **Kinetic lyrics** sings `[mm:ss.xx]` lines (typed, or a `.lrc` file, or a folder of them
  matched to the song by name) in time with the track the computer's media session is playing,
  or round by themselves when nothing plays. Untimed lines take four seconds each.
