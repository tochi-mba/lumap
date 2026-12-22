---
updated: 2026-12-22
related: [room-widgets.md, clocks.md, style-packs.md]
---
# Widgets

Timers, a calendar, the weather and other live panels for the wall.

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
  look as *Look: \<name>* and everything in the show as *Content: \<id>*.
- **Widget gallery** (a fold in the Ambient workspace) lists all 15 widget kinds with a preview
  and an *Add \<name>* button for the surface picked in *Widget surface*. The seven room and
  studio widgets (*Audio scope*, *Habit grid*, *Day agenda*, *System HUD*, *Status tiles*,
  *Breath pacer*, *Kinetic lyrics*) are only here, or by changing *Widget kind* on a widget you
  already have.

## Live widgets

Every widget has *Widget kind*, *Widget style*, *Title*, *Text* (what the text holds depends on
the kind; the box's hint says), *Wide widget layout* (about two and a half times as wide as tall,
for a shelf), *Accent colour* and *Widget brightness cap* (0.05 to 1, for a dark room). Kinds
with several looks add *Widget mode*. Live addresses for every widget: `/source/<id>/title`,
`text`, `wide`, `color` (`#rrggbb`), `peak` and `mode` (a name or its place in the list from 0).

*Local folder / file* and *Weather place* are not live values: they name a file, a folder or a
place the computer asks the internet about, so no parameter change sets them: the phone remote
(any link), OSC, MIDI, cues, rules, an assistant and the lab's parameter changes are all
refused, and the status line says so. You set them in the inspector (an ordinary edit that
undoes) or by opening a show file. The lab, which works for you on this computer with the
session's token, can also add a whole widget that already names its file, as opening a show
does. A
cue saved by an older lumap with one of them in it still opens and runs: it leaves the widget's
file or place as it is and says so once on the status line. A widget reads at most 1 MiB of a
text file, within two seconds, on a thread of its own; a longer or slower file shows the typed
*Text*. It opens only ordinary files: a folder, a pipe, a device or a Windows device name such
as `CON`, `COM1` or `NUL.txt` shows the typed *Text* at once. A file on a mapped network drive
that stops answering holds up only its own widget: after five seconds the other widgets' files
are read without it, the log says once that the file is not answering, and the widget keeps
what it showed until the drive answers again.

*Widget style* is *Minimal* (words and shapes only), *Card* (the default: thin corner brackets in
the accent colour) or *Editorial* (a rule under the title with a heavier stroke at its left end).

| Widget | What it shows | Its own settings and addresses |
|---|---|---|
| *Timer & Pomodoro* | A focus timer with a ring, then a break | *Minutes* (1 to 90), *Break minutes* (0 makes a plain timer), *Start timer* / *Pause timer*, *Reset timer*; `minutes`, `break_minutes`, `paused`, `reset` |
| *Countdown* | Days and hours to a date, hours, minutes and seconds on the last day, then how long ago | *Target date* (`YYYY-MM-DD` or `YYYY-MM-DD HH:MM`, local time); `target_date` |
| *Moon & sun* | Tonight's moon phase and how much is lit, sunrise and sunset | None. Worked out on the computer for the show's place, or a guess from the time zone when none is set |
| *Photo frame* | The PNG and JPEG photos of a folder, in name order, fading one into the next | *Local folder / file* with *Browse...*, *Seconds per photo*; `photo_seconds` |
| *Quote of the day* | One line of *Text*, a new one at local midnight | One quote per line; a name after ` -- ` |
| *To-do list* | Up to eight items, `[x]` ticked; `[ ]`, `-` or `*` open | *Local folder / file* for a text file, else *Text* |
| *Message board* | One note in large letters | *Text*; the phone remote shows the note and can send a new one |
| *Weather forecast* | Temperature, sky and a bar per hour | *Text* as typed (`14 C Clear sky`, hourly numbers on the next line); *Allow internet fetch (opt-in)* and *Weather place* |
| *Audio scope* | Moves with the music lumap hears | *Widget mode*: *Vinyl platter*, *Radial spectrum*, *Oscilloscope ribbon*, *VU meters* |
| *Habit grid* | Twelve weeks of check-ins as dots, with the streak | *Check in today* / *Undo today's check-in*; `checkin` (`YYYY-MM-DD`, a leading `-` takes a day back), `POST /api/widget/habit` |
| *Day agenda* | Today's events on a timeline and what is next | `09:00-10:00 Title` lines, or an `.ics` file in *Local folder / file* |
| *System HUD* | Gauges for this computer's processor, memory, graphics and disk | None |
| *Status tiles* | Up to six badges, `Label: Value`, one per line | *Widget mode*: *3 x 2 tiles*, *2 x 3 tiles*; `tile/0` to `tile/5`, `POST /api/widget/tile` |
| *Breath pacer* | A petal of light opening and closing to a breathing rhythm | *Widget mode*: *Box 4-4-4-4*, *4-7-8*, *Coherent 5.5-5.5* |
| *Kinetic lyrics* | `[mm:ss.xx]` lines in time with the song playing | Typed lines, or an `.lrc` file, or a folder of `.lrc` files matched to the song's title |

The numbers of a **breathing pattern** are seconds: breathe in, hold, breathe out. *4-7-8* is in for
4, hold for 7, out for 8. *Box 4-4-4-4* holds again after breathing out. *Coherent 5.5-5.5* has no
hold.

More on the room and studio widgets (what each draws, how often) is in
[Room and studio widgets](room-widgets.md).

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
  for* until a place is typed, *Fetching the weather for \<place>...* until the first forecast.
  When a new one cannot be had, the last one stays. After an hour and a half it says from when it
  is (*as of 14:20*, *as of yesterday 14:20*) and is drawn fainter; hours that have passed leave
  the bars. After two days the wall shows only *--*. The reason is never on the wall: it is in the
  widget's settings and under *Room health* in **Ambient** (*curl is not installed*, *the weather
  service could not be reached*, *no place called \<place>*). lumap tries again after 1, 2, 5 and
  10 minutes, then every 15; a name the service does not know, once a day. **Ask for the weather
  now** in the settings asks at once.

### What leaves the computer

Only the *Weather forecast*, and only with *Allow internet fetch (opt-in)* ticked on this
computer and a *Weather place* typed. A show file someone sent with the box ticked opens with it
unticked until you tick it here (see
[Agreed to on this computer](../rig/camera.md#agreed-to-on-this-computer-for-this-show)). Then, on a thread of its own, at most every half hour, lumap runs `curl` (HTTPS
only, 15 s limit) for two requests to Open-Meteo, a free service with no account or key:
`geocoding-api.open-meteo.com` with the place's name, then `api.open-meteo.com` with the
latitude and longitude that came back (three decimals). The name is sent once: until lumap closes
it remembers where the place is, and widgets that share a place ask once between them. Nothing else is sent; the answer becomes
the widget's text. Every other widget reads only the clock, local files, the phone remote,
the music lumap plays and the computer's own readings. The *Widget gallery* marks each widget
*Local* or *Local (optional net)*.
