---
updated: 2026-12-30
related: [room-widgets.md, clocks.md, style-packs.md]
---
# Widgets

Timers, a calendar, the weather and other live panels for the wall.

## Where to add them

- **The Library** (the *Library* tab of the Design workspace). The *Widgets* filter shows the *Live
  widgets* section in seven foldable groups (*Clocks*, *Time & dates*, *Music*, *Words & lists*,
  *Photos*, *This computer*, *Notifications*). Each group header can be reached and folded by
  keyboard. *Device status* is now named *Battery & Wi-Fi*; searching for `Device status` still
  finds it. Click a tile to put it on the selected surfaces (or on every surface of the projector
  when none is selected), or drag it onto a surface. Placing a widget tile on a second surface
  makes a second widget with its own settings; use *Show this one here too* in the inspector to
  share one widget across surfaces. Dragging a widget tile onto a surface that is too small or too
  blurry is refused with the reason.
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
  Every clock keeps its shape on tall (`1:3` door) and wide (`3:1` shelf) surfaces, and marks the
  top of each hour with a calm sub-6-second moment (see [Clocks](clocks.md#hour-moments)). Saved
  shows using `face = "digital"` keep opening and resolve into *Pulse*; searching for `Digits`
  still finds it.
- **Widget gallery** (a fold in the Ambient workspace) lists all 15 widget kinds with a preview
  and an *Add \<name>* button for the surface picked in *Widget surface*. All 15 are also in the
  Library under their groups.

## Live widgets

Every widget has *Widget kind*, *Widget style*, *Title*, *Text* (what the text holds depends on
the kind; the box's hint says), *Wide widget layout*, *Accent colour* and *Widget brightness cap* (0.05 to 1, for a dark room). Kinds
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

*Widget style* is *Minimal* (words and shapes only, as a new widget starts), *Card* (thin corner
brackets in the accent colour) or *Editorial* (a rule under the title with a heavier stroke at its
left end). A new widget has no *Title*: type one and it is drawn above the widget, clear it and the
widget has the whole height. A show saved with a style, a title, words or a date keeps them.

### The shape of a widget

A widget is drawn at the shape of the surface that shows it, as sharp as that surface has pixels
for, and is never stretched. Drag a corner and it follows. It is laid out in one of three ways:

- **On a door or a square** the picture is on top and the words are under it.
- **On a usual wall** the picture is on the left and the words are beside it.
- **On a strip**, a shelf or a beam, everything stands side by side.

One widget shown on several surfaces is drawn for the largest of them. On a surface of another
shape it looks stretched, and the inspector names that surface: give it a widget of its own.
*Wide widget layout* only matters while no surface shows the widget.

Words get as large as they fit and never smaller than a sixteenth of the short side; what still
does not fit ends in three dots. A letter that lumap's font does not have is left out, and the
inspector names it and tells you to pick another font or change the words. The whole picture wanders a few pixels round every eleven minutes, so that
nothing burns into a lamp or a panel. Bright colours are softly capped to stay within the widget brightness limit while keeping their hue, so nothing turns into a harsh white panel in a dark room.

| Widget | What it shows | Its own settings and addresses |
|---|---|---|
| *Timer & Pomodoro* | A focus timer with a ring, then a break; at zero it shows *Done* for 4 s and names what comes next, and a plain timer stops at zero until reset | *Minutes* (1 to 90), *Break minutes* (0 makes a plain timer), *Celebrate at the end*, *Start the next one by itself*, *Start timer* / *Pause timer*, *Reset timer*; `minutes`, `break_minutes`, `paused`, `reset` |
| *Countdown* | Days and hours to a date, hours, minutes and seconds on the last day, a calm 6 s arrival celebration, then *Since ...* counting up | *Target date* (`YYYY-MM-DD` or `YYYY-MM-DD HH:MM`, local time, or `New Year` for the next one, as a new countdown starts), *Pick a date* calendar and time picker (keyboard-navigable with *Previous month*, *Next month*, day buttons, *Include time* and *Apply date and time*, plus quick presets), *Celebrate at the end*; `target_date` |
| *Moon & sun* | Tonight's moon as it is lit (with a slow evening turn on the lit limb), its name, sunrise and sunset | None. Worked out on the computer for the show's place, or a guess from the time zone when none is set |
| *Photo frame* | The PNG and JPEG photos of a folder, in number order (2 before 10), crossing over with a slow drift and fade | *Local folder / file* with *Browse...*, *Seconds per photo*; `photo_seconds` |
| *Quote of the day* | One line of *Text*, a new one at local midnight (quiet picture when empty) | One quote per line; a name after ` -- ` |
| *To-do list* | Up to six items with open items first in file order, then done ones, and `"+N more"` when not all fit; `[x]` ticked, `[ ]`, `-` or `*` open | *Local folder / file* for a text file, else *Text* (inspector shows `Showing 6 of N: M still to do.`; each item has a checkbox that writes `[x]` or `[ ]` back to the typed lines as one undo step, or to the local file with *Undo last file tick*) |
| *Message board* | One note in large letters (quiet picture when empty) | *Text*; the phone remote shows the note and can send a new one |
| *Weather forecast* | Temperature, sky and a bar per hour (quiet picture with no digits until typed or fetched) | *Text* as typed (`14 C Clear sky`, hourly numbers on the next line); *Allow internet fetch (opt-in)* and *Weather place* |
| *Audio scope* | Moves with the music lumap hears, drawn thick enough to read at 3 m and coloured by pitch and loudness (never full white, flash-safe at fast tempos). When nothing plays, the record stands still and reads *Nothing playing* and the scopes rest as a flat line; long song titles cut with `...` and scroll slowly | *Widget mode*: *Vinyl platter*, *Radial spectrum*, *Oscilloscope ribbon*, *VU meters* |
| *Habit grid* | Twelve weeks of check-ins as dots, with the streak (up to three lines, fading changes over one second) | *Check in today* / *Undo today's check-in*; `checkin` (`YYYY-MM-DD`, a leading `-` takes a day back), `POST /api/widget/habit` |
| *Day agenda* | Today's events on a timeline and what is next (up to three lines, fading changes over one second) | `09:00-10:00 Title` lines, or an `.ics` file in *Local folder / file* |
| *System HUD* | Gauges for this computer's processor, memory, graphics and disk | None |
| *Status tiles* | Up to six badges, `Label: Value`, one per line (quiet ring when calm, steady diamond outline for an alert; never flashes, no filled panel, fading changes over one second) | *Widget mode*: *3 x 2 tiles*, *2 x 3 tiles*; `tile/0` to `tile/5`, `POST /api/widget/tile` |
| *Breath pacer* | A petal of light opening and closing to a breathing rhythm | *Widget mode*: *Box 4-4-4-4*, *4-7-8*, *Coherent 5.5-5.5* |
| *Kinetic lyrics* | `[mm:ss.xx]` lines in time with the song playing: the active line stands out large with a traveling progress bar while previous and next lines slide smoothly in and out | Typed lines, or an `.lrc` file, or a folder of `.lrc` files matched to the song's title (in number order, 2 before 10, when no file matches) |

The numbers of a **breathing pattern** are seconds: breathe in, hold, breathe out. *4-7-8* is in for
4, hold for 7, out for 8. *Box 4-4-4-4* holds again after breathing out. *Coherent 5.5-5.5* has no
hold.

More on the room and studio widgets (what each draws, how often) is in
[Room and studio widgets](room-widgets.md).

### When a widget has nothing to show

The wall shows a quiet picture of what the widget is for, in soft lines and without a word. What to
do about it is written at the top of the widget's inspector, where you can act on it. No widget
makes up an appointment, a forecast or a door that is locked. The fetched weather is the one
exception: the wall says what it waits for and how old its forecast is (below).

- *Photo frame* with no folder, a missing folder or no PNG/JPEG in it: a picture frame. A photo
  that will not decode is skipped.
- *To-do list*, *Day agenda*, *Kinetic lyrics*: a file that cannot be read falls back to the
  typed *Text*. An empty file (or a to-do file with only bare `[ ]`/`[x]` marks) shows the quiet
  picture on the wall and *This file is empty.* in the inspector. A changed file is read again
  within about two seconds.
- *Quote of the day* with no lines: quotation marks at rest, nothing invented.
- *Countdown* with a date it cannot read: a clock at rest with no words on the wall; beside
  *Target date*, the inspector says *That is not a date. Pick one, or type 2027-01-01.*
- *Moon & sun* on a day the sun does not rise or set there: *No sunrise today*.
- *Message board* with no note: a speech bubble. *Status tiles* with none: a short list.
- *Habit grid* with no check-in yet: the dots alone.
- *System HUD*: empty gauges until the first reading, and on a system it cannot read.
- *Weather forecast* with nothing typed and *Allow internet fetch (opt-in)* off: a quiet sun and
  cloud picture with no temperature or sky, and *No weather yet. Tick Allow internet fetch, or type
  today's weather below.* in the inspector. With *Allow internet fetch (opt-in)* on: *Type the
  place the weather is for* until a place is typed, *Fetching the weather for \<place>...* until
  the first forecast.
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
the music lumap plays and the computer's own readings. Clean relative files beside the show load without asking; any widget file outside the show folder
(including `..` paths or symlinks leading out) in a sent show stays empty until the owner approves
it on this computer with **Show it** (or remembers **Not this one**). Approvals are remembered per
computer. During a live show nothing is asked and the widget stays quiet.
Outside programs (MCP, the lab, SDK clients) can never approve a widget file. The *Widget
gallery* marks each widget *Local* or *Local (optional net)*.

## How a widget is made

This part is for people who write code. A widget is one function in
`crates/lumap-sources/src/widget/` that draws the whole picture as it is now. It is given a `Ctx`
(`ctx.rs`) and does not ask how large the surface is, what was drawn before or when it is drawn
next.

```rust
/// Glasses of water today: a ring that fills, and the count.
pub(crate) fn water(c: &mut Ctx<'_, '_>) {
    let (had, goal) = glasses(&c.cfg.text);
    if goal == 0 {
        quiet::picture(c); // nothing to show yet: no words
        return;
    }
    let at = c.parts(); // the picture, the main figure, the second words, for this shape
    let (x, y) = at.graphic.at(0.5, 0.5);
    let r = at.graphic.w * 0.44;
    let full = c.eased("full", had as f32 / goal as f32); // glides when it changes
    let (wide, ink) = (c.stroke(9.0), c.accent_ink(0.95).glow(0.3, 9.0));
    c.canvas.arc(x, y, r, wide, -FRAC_PI_2, TAU * full, ink);
    if let Some(k) = c.ending("done", had >= goal, 2.0) {
        c.bloom((x, y), r, k); // once, when it comes true
    }
    let ink = c.text_ink(0.96);
    c.value("had", &had.to_string(), at.main, MAIN, at.align, ink);
    let ink = c.soft_ink(1.0);
    c.words("of", &format!("of {goal} glasses"), at.second, (SECOND, LEAST), at.align, ink);
}
```

- **Units.** The short side of the surface is always 288 units. `MAIN`, `SECOND`, `SMALL` and
  `LEAST` are type sizes in them. Nothing is in pixels.
- **Places.** `c.parts()` gives three areas for the shape; `c.body()` is all of it. An `Area` is cut
  with `split_across`, `split_down`, `cells`, `cells_down` and `square`, and `area.at(0.5, 0.5)` is its
  middle. `c.arrangement()` is `Tall`, `Normal` or `Strip` for a widget that lays itself out.
- **Words.** `c.words(key, text, area, (largest, smallest), align, ink)` fits them and fades old words
  into new ones. `c.value(...)` is for numbers: the figures are equally wide and only the ones that
  changed give way. `c.line` and `c.block` do not fade.
- **Shapes.** `c.canvas` has `disc`, `ring`, `arc`, `line`, `rounded`, `rounded_outline`, `polygon` and
  `photo`. Light adds up, so order does not matter. Any other outline is
  `shape(key, bounds, ink, distance)`, with every number `distance` uses in `key`.
- **Motion.** `c.eased(key, target)`, `c.changing(key, &value, seconds)` and
  `c.ending(key, done, seconds)` ask for 30 pictures a second by themselves while they last. Any
  other motion says `c.moving_until(t)`, and `c.wake_at(t)` asks for one picture at a later moment,
  both on the clock of `c.time.elapsed`. Then the widget rests: it is looked at once a second, and
  when nothing is different nothing is painted. A `key` names one thing in one widget.
- **Cost.** Only the squares of 32 pixels that something changed in are painted again, so a small
  moving part is cheap and a large glow that moves is not. Do not change every shape a little in
  every picture: round a value that creeps.
- **Nothing to show.** Call `quiet::picture(c)`, give the kind its picture there, and write what to
  do in `quiet::advice`. Sample words for the Library go in `samples.rs`, never in the preset.

`cargo run --release -p lumap-sources --example widget_sheet -- <folder>` draws every widget and
clock on a wall, a door, a square and a strip. `empty` after the folder draws them with nothing to
show, `time` measures them, and a name after that keeps to one.
