---
updated: 2026-12-22
related: [widgets.md, ../ambient/pieces.md]
---
# Room and studio widgets

What the music, habit, agenda, computer, status, breathing and lyrics widgets show.

Room and studio widgets, all light on black with nothing drawn behind them and nothing fetched
from the internet. Every widget has a *Widget brightness cap* (OSC `/source/<id>/peak`, 0.05 to
1) for a dark room, and the ones with several looks a *Widget mode* (`/source/<id>/mode`).

- **Audio scope** moves with the music lumap hears (the beat bus): a *Vinyl platter* turning
  with the track's title beside it, a *Radial spectrum*, an *Oscilloscope ribbon* or a pair of
  *VU meters*: two needles that jump with how loud the sound is, each with a dot that stays a
  moment at the loudest point. It draws 30 times a second. Both lumap's own player and live
  system audio from other apps (on Windows) drive the spectrum and trace with sixteen frequency
  bands from 40 Hz to 12 kHz; when only a level meter is available, they follow loudness instead.
- **Habit grid** keeps twelve weeks of check-ins with the days in a row. At most three lines of
  text sit beside or under the dots (streak, label and optional note), with changes fading smoothly
  over a second without jumping. *Check in today* in the inspector, OSC `/source/<id>/checkin`
  (`YYYY-MM-DD`; a leading `-` takes a day back), or `POST /api/widget/habit` with `{}` (today
  where the show is), `{"date": ...}`, `{"undo": true}` or `{"source": id}`.
- **Day agenda** shows today's events on a timeline with a glowing needle at now, and what
  is on now or next in at most three single-line rows (when, title, then), fading smoothly over a
  second when the text or past state changes. Type `09:00-10:00 Title` lines, or choose a `.ics`
  file (repeats, all-day events and times in UTC or with a `TZID` are read, a named zone through
  the file's own `VTIMEZONE` block, winter or summer time as on that date; `EXDATE` removes a
  cancelled repeat).
- **System HUD** shows this computer's CPU, memory, graphics (or the output's frame rate) and
  disk (or temperature) as four arcs with half a minute of history. lumap asks Windows, macOS or
  Linux for the numbers every two seconds. Some computers give no temperature, and macOS never does.
  The readings stay on the computer, and lumap stops asking 20 seconds after the widget was last
  shown.
- **Status tiles** are up to six badges (`Label: Value`, 3 x 2 or 2 x 3 on a usual wall, in a row
  on a strip, one under another on a door), each with a hairline outline and no filled panel. Calm
  badges show a quiet ring; a value that needs attention (like *Open*, *Offline* or *Low*) shows a
  steady diamond outline beside its word, never flashing or blinking. Long labels and values stay
  to one line each and fade smoothly over a second when they change. Set one with OSC
  `/source/<id>/tile/<0-5>` or `POST /api/widget/tile` `{"tile": 0, "text": "Door: Open"}` (or
  `"label"` and `"value"`; `"source"` for a widget other than the first), from Home Assistant or a
  shortcut.
- **Breath pacer** opens and closes a flower of light to *Box 4-4-4-4*, *4-7-8* or
  *Coherent 5.5-5.5* (5.5 s in, 5.5 s out) breathing, naming each stage and its seconds. The room lamp's
  *Paced breath* and the breath rumble follow it.
- **Kinetic lyrics** shows the words of the song that plays, line by line. It takes them from an
  **LRC** file: a small text file with the words of a song and the time of each line
  (`[mm:ss.xx]`). Type the lines, or choose one `.lrc` file or a folder of them, matched to the song
  by name. They go in time with the song the computer is playing, or round by themselves when nothing plays. Untimed lines take four seconds each.

## Moon and sun, message board and weather

Wall widgets: *Moon & sun* works out sunrise and sunset for the Ambient scene's location (the
time zone's guess only when none is set). A *Message board* can be rewritten from the phone
remote's Show tab, OSC `/source/<id>/text` or `POST /api/widget/message` with `{"text": ...}`
(and `"source": id` when there are several). The *Weather forecast* card shows a quiet picture with no temperature or sky until you type
weather or turn on *Allow internet fetch (opt-in)* and type a *Weather place*: then it fetches the
forecast for that place from the free Open-Meteo service every half hour. When it cannot, the last forecast stays and
says how old it is ([when a widget has nothing to
show](widgets.md#when-a-widget-has-nothing-to-show)). Two requests leave the computer: the place's name, as typed, goes to `geocoding-api.open-meteo.com`,
which answers with its latitude and longitude; those, rounded to three decimals (about 100 m),
go to `api.open-meteo.com` for the forecast. The name is sent once, not every half hour. Nothing
else is sent.
