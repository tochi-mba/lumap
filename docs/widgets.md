# Widgets, clocks and looks

Part of the [lumap manual](manual.md). This page covers the content that needs no media file:
live widgets, clocks, the status and notice panels, style packs, Mote the pet, 3D illusions and looks.

For putting any of them in the between-shows scene (pieces, hours of the day, atmospheres), see
[Ambient: between shows](ambient.md).

## Where to add them

- **The Library** (the *Library* tab of the Design workspace). The *Widgets* filter shows the *Live widgets* section: *Now
  playing*, *Device status*, *Pulse clock*, *Orbit clock*, *Clock with hands*, *Clock with
  digits*, *Notifications banner*, *Notifications glow*, then the wall widgets *Timer &
  Pomodoro*, *Countdown*, *Moon & sun*, *Photo frame*, *Quote of the day*, *To-do list*,
  *Message board* and *Weather forecast*. Click a tile to put it on the selected surfaces (or on
  every surface of the projector when none is selected), or drag it onto a surface. A widget
  placed on a surface more than twice as wide as tall starts with *Wide widget layout* on.
  Right-click a tile for *Apply to selected surfaces*, *Apply to all on this projector*, *Add to
  Ambient scene* and *Inspect settings...*. The *Creatures & 3D* filter holds *Mote Pet* and the
  3D illusions; the *Looks* filter holds the looks.
- **+ Add** at the top of the Library: *Clock* (a clock with hands), *Generator*, *Mote Pet* and
  *3D Illusion*.
- **The Ambient workspace.** *Ambient surface*, *Ambient content* and *Add to ambient* put one
  piece on a surface. *Ambient content* lists every clock face by name (*Clock with hands*, *Clock
  with digits*, *Orbit clock*, *Pulse clock*, *Word clock*, *Split flap clock*, *Sun horizon
  clock*, *Bauhaus clock*), *Notifications banner*, *Notifications glow*, *Now playing, atelier*
  (and *minimal*, *neon*, *retro*), *Device status, orb* (and *minimal*, *neon*, *retro*), every
  look as *Look: <name>* and everything in the show as *Content: <id>*.
- **Widget gallery** (a fold in the Ambient workspace) lists all 15 widget kinds with a preview
  and an *Add <name>* button for the surface picked in *Widget surface*. The seven room and
  studio widgets (*Audio scope*, *Habit grid*, *Day agenda*, *System HUD*, *Status tiles*,
  *Breath pacer*, *Kinetic lyrics*) are only here, or by changing *Widget kind* on a widget you
  already have.

## Put text where it can be read

Words and clock figures need a surface that is in focus, flat and dark.

- After a scan, the Library says *Best for clock/text: <surface>* (click it to select that
  surface), and warns in the live colour when a target surface is out of focus or read badly; hover for why.
- The *Widget gallery* checks the surface first. A surface smaller than 48 x 32 projector pixels,
  or one the scan found blurred, greys out every *Add* button with the reason, for example
  *... is too blurry for small text: pick a sharper surface, or refocus the projector and scan
  again.* With no scan only the size is checked.
- A clock's inspector offers *Flat sharp bands for text* from the scan: *Use <projector> ·
  <band>* moves the surface showing the clock onto that band.
- A widget is light on black: nothing is drawn behind it, so where it is clear the wall stays
  dark.

## Live widgets

Every widget has *Widget kind*, *Widget style*, *Title*, *Text* (what the text holds depends on
the kind; the box's hint says), *Wide widget layout* (about two and a half times as wide as tall,
for a shelf), *Accent colour* and *Widget brightness cap* (0.05 to 1, for a dark room). Kinds
with several looks add *Widget mode*. Live addresses for every widget: `/source/<id>/title`,
`text`, `wide`, `color` (`#rrggbb`), `peak` and `mode` (a name or its place in the list from 0).

*Widget style* is *Minimal* (words and shapes only), *Card* (the default: thin corner brackets in
the accent colour) or *Editorial* (a rule under the title with a heavier stroke at its left end).

| Widget | What it shows | Its own settings and addresses |
|---|---|---|
| *Timer & Pomodoro* | A focus timer with a ring, then a break | *Minutes* (1 to 90), *Break minutes* (0 makes a plain timer), *Start timer* / *Pause timer*, *Reset timer*; `minutes`, `break_minutes`, `paused`, `reset` |
| *Countdown* | Days and hours to a date, hours, minutes and seconds on the last day, then how long ago | *Target date* (`YYYY-MM-DD` or `YYYY-MM-DD HH:MM`, local time); `target_date` |
| *Moon & sun* | Tonight's moon phase and how much is lit, sunrise and sunset | None. Worked out on the computer for the show's place, or a guess from the time zone when none is set |
| *Photo frame* | The PNG and JPEG photos of a folder, in name order, fading one into the next | *Local folder / file* with *Browse...*, *Seconds per photo*; `path`, `photo_seconds` |
| *Quote of the day* | One line of *Text*, a new one at local midnight | One quote per line; a name after ` -- ` |
| *To-do list* | Up to eight items, `[x]` ticked; `[ ]`, `-` or `*` open | *Local folder / file* for a text file, else *Text* |
| *Message board* | One note in large letters | *Text*; the phone remote shows the note and can send a new one |
| *Weather forecast* | Temperature, sky and a bar per hour | *Text* as typed (`14 C Clear sky`, hourly numbers on the next line); *Allow internet fetch (opt-in)* and *Weather place*; `place` |
| *Audio scope* | Moves with the music lumap hears | *Widget mode*: *Vinyl platter*, *Radial spectrum*, *Oscilloscope ribbon*, *VU meters* |
| *Habit grid* | Twelve weeks of check-ins as dots, with the streak | *Check in today* / *Undo today's check-in*; `checkin` (`YYYY-MM-DD`, a leading `-` takes a day back), `POST /api/widget/habit` |
| *Day agenda* | Today's events on a timeline and what is next | `09:00-10:00 Title` lines, or an `.ics` file in *Local folder / file* |
| *System HUD* | Gauges for this computer's processor, memory, graphics and disk | None |
| *Status tiles* | Up to six badges, `Label: Value`, one per line | *Widget mode*: *3 x 2 tiles*, *2 x 3 tiles*; `tile/0` to `tile/5`, `POST /api/widget/tile` |
| *Breath pacer* | A petal of light opening and closing to a breathing rhythm | *Widget mode*: *Box 4-4-4-4*, *4-7-8*, *Coherent 5.5-5.5* |
| *Kinetic lyrics* | `[mm:ss.xx]` lines in time with the song playing | Typed lines, or an `.lrc` file, or a folder of `.lrc` files matched to the song's title |

More on the room and studio widgets (what each draws, how often) is in
[Ambient: between shows](ambient.md).

### When a widget has nothing to show

- *Photo frame* with no folder, a missing folder or no PNG/JPEG in it: an outline and its *Text*
  (*Choose a folder of photos in the inspector* at first). A photo that will not decode is
  skipped.
- *To-do list*, *Day agenda*, *Kinetic lyrics*: a file that cannot be read falls back to the
  typed *Text*. A changed file is read again within about two seconds. An empty list says
  *Nothing to do*.
- *Countdown* with a date it cannot read: *Set a date as YYYY-MM-DD*.
- *Moon & sun* on a day the sun does not rise or set there: *No sunrise today*.
- *Message board* with no note: *Send a note from the phone remote*.
- *System HUD*: *Reading this computer...* until the first reading; on a system it cannot read
  (anything but Windows and Linux today), *This system gives no readings yet*.
- *Weather forecast* with *Allow internet fetch (opt-in)* on: *Type the place the weather is
  for* until a place is typed, *Fetching the weather for <place>...* while it waits, and *No
  weather: <reason>* when it fails (*curl is not installed*, *the weather service could not be
  reached*, *no place called <place>*). It tries again after five minutes.

### What leaves the computer

Only the *Weather forecast*, and only with *Allow internet fetch (opt-in)* ticked and a *Weather
place* typed. Then, on a thread of its own, at most every half hour, lumap runs `curl` (HTTPS
only, 15 s limit) for two requests to Open-Meteo, a free service with no account or key:
`geocoding-api.open-meteo.com` with the place's name, then `api.open-meteo.com` with the
latitude and longitude that came back (three decimals). Nothing else is sent; the answer becomes
the widget's text. Every other widget reads only the clock, local files, the phone remote,
the music lumap plays and the computer's own readings. The *Widget gallery* marks each widget
*Local* or *Local (optional net)*.

## Clocks

8 clock faces. A clock shows the computer's local time.

| *Clock face* | What it looks like | Wide | 12/24 h | Seconds |
|---|---|---|---|---|
| *Hands* | Hands on a dial; reads at a glance on a round object | no | no | yes |
| *Digits* | Seven-stroke digits | yes | yes | yes |
| *Orbit* | Hour dots and two hands; the minute counts down round the rim as a ring of dots | no | no | yes |
| *Pulse* | Large digits with a ticking colon; the minute counts down as a row of dots underneath | yes | yes | yes |
| *Words* | A word clock: eleven letters by ten, the time lit in words to the five minutes, a corner dot per minute past | no | no | no |
| *Split flap* | Hours and minutes on big dim tiles with a hinge; a tile flips when its number changes | yes | yes | yes |
| *Sun horizon* | Today's arc of daylight, the sun (or the moon) on it where it is now, the time under | no | yes | yes |
| *Bauhaus* | An oversized hour, a hairline cross, a wedge that turns with the hour, a bar for the minute, a sweep for the seconds | yes | yes | yes |

Settings: *Clock face*, *Show seconds*, *24 hours*, *Wide digits* (each greyed out where the table
says no), *Clock glow* and *Clock colour*. Addresses: `/source/<id>/face` (a name such as
`split_flip`, the menu label, or the place in the menu from 0), `seconds`, `hours24`, `wide`,
`glow` (0 to 1) and `color/r`, `color/g`, `color/b`, `color/a`. *Sun horizon* uses the place set
under the Ambient scene's day parts. More on each face: [Ambient: between shows](ambient.md).

## Status, now playing and notices

- **Device status** shows the laptop's battery, its Wi-Fi and the linked phone's battery.
  Settings: *Status style* (*Orb*, *Minimal*, *Neon*, *Retro*), *Status layout* (*By shape*, *In a
  row*, *In a stack*), *Show the laptop battery*, *Show the Wi-Fi*, *Show the phone battery*,
  *Show status labels*, *Show the network name* (off: the network's name stays off the wall),
  *Status colour of its own* with *Status colour*, and *Status brightness*. Addresses:
  `/source/<id>/style`, `layout`, `show_laptop`, `show_wifi`, `show_phone`, `show_labels`,
  `show_ssid`, `color` (`#rrggbb` or `auto`), `peak`, `wide`. Read on Windows only, every 20
  seconds while a panel is shown; nothing is sent anywhere. Other systems show each item as
  unknown.
- **Now playing** shows the track the computer is playing, a spectrum, the speaker volume and
  the track's progress. Settings: *Now playing style* (*Atelier*, *Minimal*, *Neon*, *Retro*),
  *Show album art*, *Show visualizer*, *Show volume bar*, *Show track progress*, *Now playing
  colour of its own* with *Now playing colour*, and *Now playing brightness*. Addresses:
  `/source/<id>/style`, `show_art`, `show_visualizer`, `show_volume`, `show_progress`, `color`,
  `peak`, `wide`. The track is read from Windows' media session; other systems have no reader yet.
- **Notifications banner** and **Notifications glow** put the computer's notifications on the
  wall (Windows). *Send test notification* in either inspector shows a sample. Every setting is
  described in [Ambient: between shows](ambient.md).

## Style packs

9 style packs. A pack recolours clocks, both notification panels, device status, now playing
(only with *Show album art* off) and every widget but the photo frame, wherever they are shown.
It only recolours light already drawn, so it never puts a plate on the wall, and it is tuned
against the scanned wall colour. Warning reds take the pack's alert colour, so a warning still
reads as one.

| Pack | Address value | Look |
|---|---|---|
| *Minimal* | `minimal` | White on black, hairline strokes, no glow |
| *Neon* | `neon` | Cyan and magenta with a soft halo |
| *Retro LCD* | `retro_lcd` | Amber and teal, like an LCD |
| *Organic* | `organic` | Warm sage and ochre with a slow shimmer |
| *Ink on paper* | `ink_on_paper` | Warm sepia, for pale walls |
| *Gallery* | `gallery` | Cream ivory and bronze |
| *Horology* | `horology` | Champagne figures and brass on black |
| *Cinema* | `cinema` | Warm tungsten with no blue, low glare |
| *Synthwave* | `synthwave` | Ice white with ultraviolet and magenta-amber bloom |

Pick one for the whole scene in the Ambient workspace (*Style pack* under *Timing, style &
daylight*), on Perform and the LIVE LOCK console (*Ambient theme*), or from the phone remote;
*Default* is no pack. One piece can differ: *Customize*, then *Piece style* (*Scene* follows the
scene's pack). Addresses: `/ambient/style_pack` and `/ambient/piece/<id>/style_pack` (a name,
or empty or `none` for no pack). An automation can also set one.

## Mote, the pet

A small creature drawn live, walking a path on its surface. Add it with the *Mote Pet* tile or
*+ Add* > *Mote Pet*. Settings: *Pose* (*Idle*, *Walk*, *Sit*, *Leap*, *Sleep*, *Greet*), *Mood*
(*Calm*, *Playful*, *Curious*, *Sleepy*; it also sets how briskly it walks), *Path* (where it
stands along its path), *Scale*, *Pet colour*, *Path waypoints* (*+ Waypoint*, *Reset path*, an x
and y per point; with none it walks a flat ledge near the bottom), and *Patrol speed* (in the
*Walk* pose it walks the path and back by itself; 0 walks on the spot). After a scan, *Snap path
to scanned ledge* puts its path on the longest ledge under its surface, *Roam every ledge* walks
them all, and *Ledge to walk* picks one. Without a scan or a ledge the button is greyed out and
says why (*Scan this projector in Setup first, ...*, *The scan found no ledge under the surface
Mote is on.*). Addresses: `/source/<id>/pose`, `mood` (by name), `position`, `scale`, `patrol`.

## 3D illusions

An object drawn so it looks solid from one seat: *3D Globe* (a turning banded sphere),
*Recessed Box Hole* (a hole into the wall) and *Floating 3D Sprite* (a glowing billboard). Add one
from the *Creatures & 3D* tiles or *+ Add* > *3D Illusion*. Settings: *3D Shape*, *Viewpoint*,
*Radius*, *Anchor X*, *Anchor Y*, *Depth* (under 1 it floats in front of the wall, over 1 it sits
behind it; for the box hole, how deep the hole goes), *Spin speed* and *Illusion colour*.
Addresses: `/source/<id>/radius`, `spin_speed`, `position/x`, `position/y`, `position/depth`.

A viewpoint is a seat: in the scan's *Walk around the room (one camera)*, tick *I watch from
here* on a photo spot. With no viewpoint (*(none)*), or one without four usable points, the
object is drawn with no warp for any seat, so the 3D effect does not hold.

## Looks

57 looks: ready-made generators, each with a colour, speed and blend mode. They are grouped by
category, in this order: *Scenes* (21), *Illusions* (7 optical illusions that hold from anywhere
in the room), *Edges* (3), *Facade* (9), *Nature* (7), *Party* (3), *Romance* (2), *Seasonal* (3)
and *Classic* (2).

- In the **Library**, the *Looks* filter shows every category; the *All* view shows the first
  and *Show every look* unfolds the rest. Each tile has a small moving preview; hover for where
  it works best. Search
  finds a look by name, description or category.
- **On the welcome screen**, *Try a look* puts one on every surface.
- **In the Ambient workspace**, *Ambient content* lists each as *Look: <name>*.
- **From the command line**, `lumap looks` prints every look with its category and one line on
  where it works; `lumap new FILE --look NAME` writes the demo with that look on every surface.

A look becomes a generator source in the show, so its tint and speed change in the inspector like
any source. *+ Add* > *Generator* adds a plain generator by category instead:
61 patterns in 9 groups.
