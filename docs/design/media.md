---
updated: 2026-12-22
related: [library.md, screens.md, ../get-started/files.md]
---
# Images, video and other content

Add your own files, and know every kind of content lumap has.

Drag a photo or a film from a folder onto a surface and let go: it is on that surface.
*Add media…* in the menu does the same without the mouse, for the surface that is selected.

## Drag files onto a surface

While a file is over lumap, the surface under the pointer lights up and lumap says where the
file will go, by name. Dropping works on the canvas, in the view of all projectors, in the
whole-room view, and in a projector's own window.

| Where you let go | What happens |
|---|---|
| On a surface | The surface shows the file. What it showed before stays in the Library |
| In the picture, between surfaces | A new surface is made there |
| On a projector with no surfaces | The file fills the whole picture |
| Beside the picture, or on a panel | It goes where *Add media…* would put it |

It is one step to undo. A locked surface takes files too: locking holds its shape, not its
content. When the surface is hidden or its projector is switched off, lumap says that the wall
does not show the file yet.

On Windows the first file you drag after starting lumap can take a few seconds to light up a
surface, because Windows does not tell a window where a dragged file is and lumap has to ask.
You can let go before that. If lumap still cannot tell where you let go, the selected surface
gets the file, and lumap says so.

### Several files at once

lumap asks what they should do:

- *One after another*: they take turns in the place where you let go, 8 seconds each, with a
  soft change between them. *Each is up for* in the content's settings changes the time (2
  seconds to an hour), and *Earlier* moves one up in the order.
- *One on each surface*: the first goes where you let go, the others on the other surfaces of
  that projector, from left to right. The list shows which goes where. Files that are left over
  go into the Library.

Escape adds none of them. lumap takes 20 files at a time. A folder counts as the photos and
films in it, unless it holds 25 or more pictures numbered in a row: that is a film made of frames.

### Files that do something else

- A song (mp3, wav, flac, m4a, ogg and the other audio files) joins the show's music. When
  nothing else was dropped with it, lumap opens Perform on the Music card.
- A room mapping (`.lumap-map.toml`) is applied to the show.
- A film lumap cannot play is left out too: see [What a film loses](#what-a-film-loses).
- A file lumap cannot show is left out, and lumap says why. HEIC, WebP, TIFF and BMP pictures
  are such files: save them as JPEG or PNG first.

During a live show nothing you drop changes the wall. Leave the show to add files.

## What a film loses

lumap looks at a film before it goes up, which takes a moment, and a card says what will be
different on the wall. *Dismiss* puts the card away.

| The card says | What it means |
|---|---|
| "plays without its sound" | lumap plays a film's picture only. *Add the film's sound to the show's music* puts it at the end of the show's [music](../perform/music.md). It plays when the music plays, not each time the film shows |
| "looks cut off, so the film ends too soon" | A copy or a download stopped before the file was whole. Copy it again: see [A film that ends too soon](#a-film-that-ends-too-soon) |
| "is shown at 1080p" | A film larger than full HD (1920 by 1080) is made smaller while it plays |

A film lumap cannot play is not added, and the surface keeps what it showed. That is a kind of
film the ffmpeg lumap uses cannot read, or a file that is damaged or still being copied. Save it
as MP4 (H.264) in another program and drop that. Without ffmpeg, or when a film takes more than
8 seconds to look at, it goes up without a word. When you drop several files, the question about
them says it. *Relink file…* does not look at the film first.

## Add media, or paste

*Add media…* opens a file dialog. The files go on the selected surfaces. With a projector
selected they get a new surface over its whole picture, and with nothing selected they go into
the Library. Hold the pointer over the button to read which it will be.

`Ctrl+V`, or *Paste a picture or files* in the menu, does the same with a picture or files you
copied in another program. It takes a second or two. A pasted picture is kept as a PNG file in a
folder named `pasted`, beside the show or, for a show that was never saved, beside lumap's
settings. Pasting works on Windows only for now.

*Add frame folder…* (also in the Library's *+ Add* ▸ *Advanced*, beside *Spout receiver*) adds a
folder of numbered pictures as a film. *Relink file…* in a content's menu points it at another
file, which may be another kind: a photo can become a film.

What *+ Add* makes goes on the selected surfaces; with none selected the status line says to
drag it onto one. The Library's *All* view opens on its first category of looks: *Show every
look* unfolds the rest, and a search shows every match.

## Where files may be

Every picture, film, frame folder and song a show names must be a file on this computer. A
path that is a web address (`http://...`), a network share (`\\server\share\...`) or a
Windows device path is refused when the show opens, and the status line says which source it
was; this keeps a show someone sent you from fetching anything or reaching another machine. The
same goes for every other file or folder a show names: a widget's photo folder, to-do, calendar
and lyric files (also when a cue or a controller sets the path live), the companion's avatar and
rig pictures, custom clock, chime and soundboard sounds, and a projector's scan folder. Those are
read as missing (the widget shows its placeholder, the companion its drawn face, the sound its
built-in one). To use a file from a share, copy it onto this computer first (a mapped drive
letter such as `Z:` still works).

## Kinds of content

| Kind | Notes |
|---|---|
| Test pattern | Grid, bars, checker, ramp. The grid has a crosshair and a circle to reveal aspect errors: it is drawn at the shape of the surface that shows it, so the circle is round on the wall when the surface is mapped true |
| Solid | Colour with alpha |
| Image | PNG, JPEG. A phone photo stands the way it was taken (its EXIF direction), and its thumbnail matches. A photo longer than 4096 pixels on its longest side is shrunk to 4096 on that side, keeping its shape. A still photo of up to 256 megapixels opens, so the 108 and 200 megapixel photos of today's phones do (it is shrunk to 4096 straight after it is read, and a 200 megapixel photo needs about 600 MB for that moment); a GIF or a sequence frame may have up to 100 megapixels, because its frames add up. Anything bigger is refused before it is decoded, with a sentence saying it is too big to open, so a huge file cannot use up the computer's memory. A photo added or changed during a show opens in the background: the surface keeps what it showed until the photo is ready, and one that will not open leaves the surface as it was (see [Content that cannot be shown](#content-that-cannot-be-shown)) |
| Video | Any format `ffmpeg` decodes. The installer bundles ffmpeg; see [Where ffmpeg comes from](../get-started/files.md#where-ffmpeg-comes-from) |
| Sequence | Folder of numbered PNG/JPEG frames, or a GIF, with a frame rate. A GIF, or a folder loaded whole, keeps at most 1 GB of frames; later frames are left out and the log says so. One opened with a show, or added or changed during one, is read in the background like a photo: its surface keeps what it showed until it is ready, and one that will not open leaves the surface as it was |
| One after another | Photos, films or other content that take turns on one surface, with a soft change between them. Made by dropping several files |
| Generator | 63 patterns in nine groups, speed and tint: **Scenes** (painted rooms, windows and alcoves), **Illusions** (optical illusions tuned for a wall), **Edges** (edge chase, neon outline, scanner, somebody's in there), **Facade** (breathing bricks, night windows, Tetris, wire cube, topo contours, Bauhaus grid, sun shafts, window light, CRT phosphor, kinetic moire), **Nature** (rain on glass, campfire, northern lights, starfield, hearth embers, solar nebula, ink flow), **Party** (disco floor, kaleido, laser lissajous), **Romance** (anniversary, candlelight), **Seasonal** (cherry blossoms, sky lanterns, frost crystal), **Classic** (plasma, noise, colour cycle, strobe, radar, grid pulse). With `audio_reactive = true` (`/source/<id>/audio_reactive`, off when not given) a generator moves with the songs and ambient sounds that play: the laser's rays, the embers' sparks and the seasonal and architectural looks answer each beat in their own way, every other pattern dims a little between beats and comes back to full on each one; nothing changes while nothing plays, and the looks answer at most three beats a second. What a pattern does not light is true black, so the projector throws nothing there. A pattern is drawn at the shape of the surface that shows it; a scene painted from a tall photograph keeps the photograph's shape. No pattern is drawn faster than three flashes a second, because that can trigger seizures in people with photosensitive epilepsy: a speed that asks for more is held, and the inspector and `lumap validate` say so ([No look flashes too fast](looks.md#no-look-flashes-too-fast)). The strobe flashes 2.5 times a second at speed 1 and is held at speed 1.2 |
| Spout | Windows builds: any Spout sender by name (empty = the active sender). For a picture over the whole room, see [TouchDesigner, step by step](../developers/touchdesigner.md) |
| Room view | Other content laid over the camera's picture of the room, each scanned projector showing its share; see [Design on the room](design-on-the-room.md) |
| Room edges | The room's edges from a projector's scan, in camera space, as content for a room view |
| Camera | The live picture of the show's camera; see [The camera as content](camera-as-content.md) |
| Screen or window | Live application window or whole display on Windows with one-press **Cover all** privacy; see [Screens and windows](screens.md) |
| Room, Paint | Room effects and painting with light or a hand; see [Room effects](room-effects.md) |
| Clock, Notifications, Notice glow, Device status, Now playing, Widget | Live panels; see [Widgets](widgets.md) |
| Pet, Illusion | A creature that walks the room and 3D illusions; see [Mote and 3D illusions](creatures-and-illusions.md) |

A photo or a film keeps its shape when you put it on a surface, also a film from a DVD, whose pixels
are not square. [Picture
shape](surfaces.md#picture-shape) says how, and which part of it stays in view.

## Content that cannot be shown

A file that is missing, will not open or stops in the middle never puts an error on the wall.
Its surface keeps the last good picture. If it has none, the surface is not drawn: what is
under it shows, or true black. A crossfade to it fades to nothing.

| What happened | On the wall | On your screen |
|---|---|---|
| The file is missing or will not open, or ffmpeg is not there | The last picture, or nothing | Which file, and why |
| A film stops in the middle | The last picture | The same |
| A folder of pictures goes away while it plays (a drive that was pulled out) | The last picture | The same |
| A Spout sender goes away | The last picture | The same |
| The camera or a shared screen goes away | See [The camera as content](camera-as-content.md) and [Screens and windows](screens.md) | Its own row says so |

Your screen says it in every place you may look. The Library shows a magenta and black tile, and
a row with the reason and **Relink file...** to pick the file again. The canvas draws a frame
with the reason over the surface, and the inspector and the status bar (*No picture: ...*) say it
too. None of this is ever sent to a projector. The recording of a show is filmed through the
camera, so it has what the wall had.

lumap looks for the file again by itself, every few seconds, and shows it when it is back: a
drive that is plugged in again, a copy that has finished, a file you put right. A film that had
played goes on from where it stopped. A file that has not changed is tried again once a minute.

### A film that ends too soon

When a copy or a download stops halfway, the film plays up to there. Then it goes back to its
start, or keeps its last picture if it does not loop, as if it were over. The wall says nothing.
Its row in the Library and its settings say it, with a caution sign:

- "The file of this film looks cut off, so the film ends too soon. Copy it again." lumap reads
  this in the file of an MP4, MOV, MKV or WebM film as soon as it plays.
- "This film ends at 1:12 of 3:40: the file looks cut off. Copy it again." You read this once a
  film that does not loop has played to where it breaks off.

Copy the whole file over the broken one and press **Restart** in the film's settings, or use
**Relink file...** to pick another copy. A film that loops and is of another kind (AVI, for
example) starts over without a word.

`lumap render` draws the same as the wall and prints a warning for each file it could not open.

## Play, loop and speed

Video, sequences and generators share a **transport**: play/pause, loop, speed, restart. They
are also parameters (`/source/<id>/play`, `/loop`, `/speed`, `/restart`) so cues, OSC and MIDI
drive them.
