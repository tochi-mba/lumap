---
updated: 2026-12-22
related: [library.md, screens.md, ../get-started/files.md]
---
# Images, video and other content

Add your own files, and know every kind of content lumap has.

## Drag files onto a surface

1. Open the folder with your photo or film beside lumap.
2. Drag the file over a surface. The surface lights up, and lumap says where the file will go.
3. Let go.

**You should see:** the photo or the film on that surface. It is one step to undo.

You can drop on the canvas, in the view of all projectors, in the whole-room view and in a projector's
own window.

| Where you let go | What happens |
|---|---|
| On a surface | The surface shows the file. What it showed before stays in the Library |
| In the picture, between surfaces | A new surface is made there |
| On a projector with no surfaces | The file fills the whole picture |
| Beside the picture, or on a panel | It goes where *Add media...* would put it |

A locked surface takes files too: locking holds its shape, not its
content. When the surface is hidden or its projector is switched off, lumap says that the wall
does not show the file yet.

**If it goes wrong:**

- On Windows the first file you drag can take a few seconds to light up a surface. You can let go before
  that. If lumap cannot tell where you let go, the selected surface gets the file, and lumap says so.
- lumap leaves the file out and says why: it cannot show that kind. Save HEIC, WebP, TIFF and BMP
  pictures as JPEG or PNG first.
- Nothing changes during a live show: leave the show to add files.

### Several files at once

lumap asks what they should do:

| Choose | What happens |
|---|---|
| *One after another* | They take turns where you let go, 8 seconds each, with a soft change between them. *Each is up for* in the content's settings changes the time, and *Earlier* moves one up in the order. |
| *One on each surface* | The first goes where you let go, the others on the other surfaces of that projector, from left to right. The list shows which goes where. Files that are left over go into the Library. |

`Escape` adds none of them. lumap takes 20 files at a time. A folder counts as the photos and
films in it, unless it holds 25 or more pictures numbered in a row: that is a film made of frames.
Photos and films in that folder are taken in number order (`IMG_2` before `IMG_10`).

### Files that do something else

- A song (mp3, wav, flac, m4a, ogg and the other audio files) joins the show's music. When
  nothing else was dropped with it, lumap opens Perform on the Music card.
- A room mapping (`.lumap-map.toml`) is applied to the show.

## Add media, or paste

| To do this | Do this | Where it goes |
|---|---|---|
| Choose files in a window | *Add media...* | On the selected surfaces. With a projector selected, on a new surface over its whole picture. With nothing selected, into the Library, or over the first projector's whole picture when it has no surfaces yet. |
| Paste a picture or files you copied | `Ctrl+V`, or *Paste a picture or files* | The same. It works on Windows and Linux. It has not been tried on a Mac yet. |
| Add a folder of numbered pictures as a film | *Add frame folder...*, also in the Library under *+ Add* > *Advanced* | The same. Pictures play in number order (2 before 10) |
| Point content at another file | *Relink file...* in the content's menu | A photo can become a film |

Hold the pointer over *Add media...* to read where the files will go.

On Linux, lumap reads what you copied through a small free program: `wl-paste` (the package
`wl-clipboard`) on a Wayland desktop, `xclip` (the package `xclip`) on an X11 one. When it is
missing, lumap says which one to install. Files that are not on this computer, such as those on a
network address, are not fetched: save them here first.

A pasted picture is kept as a PNG file in a folder named `pasted`, beside the show. For a show that was
never saved it is beside lumap's settings.

## Where files may be

Every picture, film, frame folder and song a show names must be a file on this computer. lumap refuses:

- a web address (`http://...`)
- a network share (`\\server\share\...`)
- a Windows device path

The status line says which one it was. This keeps a show that someone sent you from fetching anything or
reaching another machine.

The same goes for every other file a show names, such as a widget's photo folder, a calendar, the
companion's pictures, your own sounds and a projector's scan folder. Those count as missing: the widget
shows its placeholder, the companion its drawn face, and the sound is the built-in one.

To use a file from a share, copy it onto this computer first. A mapped drive letter such as `Z:` works.

## Kinds of content

| Kind | What it is |
|---|---|
| Test pattern | Grid, bars, checker and ramp, to line things up: see [Test patterns](../rig/test-patterns.md) |
| Solid | One colour, as clear or as strong as you like |
| Image | A PNG or JPEG file: see [Large photos and GIFs](#large-photos-and-gifs) |
| Video | Any film that `ffmpeg` can read. The installer has it: see [Where ffmpeg comes from](../get-started/files.md#where-ffmpeg-comes-from) |
| Sequence | A folder of numbered PNG or JPEG pictures, or a GIF, shown as a film |
| One after another | Photos, films or other content that take turns on one surface. Made by dropping several files |
| Generator | 74 patterns in nine groups, with speed and tint: see [Looks](looks.md) |
| Spout | The picture of another program on Windows. No name means the active sender: see [TouchDesigner, step by step](../developers/touchdesigner.md) |
| Room view | Other content laid over the whole room: see [Design on the room](design-on-the-room.md) |
| Room edges | A light along the edges of your room: see [Design on the room](design-on-the-room.md#light-the-edges-of-the-room) |
| Camera | The live picture of the show's camera: see [The camera as content](camera-as-content.md) |
| Screen or window | A window or a whole display, live, on Windows, with **Cover all** for privacy: see [Screens and windows](screens.md) |
| Room, Paint | Room effects, and painting with light or a hand: see [Room effects](room-effects.md) |
| Clock, Notifications, Notice glow, Device status, Now playing, Widget | Live panels: see [Widgets](widgets.md) |
| Pet, Illusion | A creature that walks the room, and 3D illusions: see [Mote and 3D illusions](creatures-and-illusions.md) |

**Warning:** more than 3 flashes a second can trigger seizures in people with photosensitive epilepsy.
lumap holds each generator below that, the strobe too, but a film, a shared
window or another program's picture can flash faster: see
[No look flashes too fast](looks.md#no-look-flashes-too-fast).

A photo or a film keeps its shape when you put it on a surface, also a film from a DVD, whose
pixels are not square. [Picture shape](surfaces.md#picture-shape) says how, and which part of it stays
in view.

## Large photos and GIFs

- **A phone photo.** It stands the way it was taken.
- **A large photo.** One longer than 4096 pixels is shrunk to 4096 on that side and keeps its shape. A
  photo of up to 256 megapixels opens, so those of today's phones do.
- **A GIF or a frame of a sequence.** It may have up to 100 megapixels. All its frames together may take
  1 GB: later frames are left out.
- **Anything larger.** It is refused, with a sentence that says it is too big to open.
- **During a show.** A new photo, GIF or sequence opens in the background. The surface keeps what it
  showed until the new one is ready.
- **Colours.** A photo saved in Display P3 (iPhones do), Adobe RGB or another wide colour space is shown in
  the right colours for a projector, from the colour profile in the file. A film of 720 lines or more (or
  1280 wide) that does not say how its colours are stored is read as BT.709, as video players do. An HDR
  film (iPhone HLG, HDR10 PQ) is mapped to the projector's BT.709 range when `ffmpeg` includes `zscale`
  and `tonemap`, placing diffuse white (203 nits, ITU-R BT.2408) near ordinary white (about 245 of 255),
  keeping blacks true and rolling highlights off smoothly instead of clipping. A VP8 or VP9 WebM with a
  transparent background stays transparent.
- **Dark photos and black.** At default projector colour settings lumap sends exact black
  (`0, 0, 0`) for true black pixels in a photo, with no grey lift added. If a dark photo still
  shows a grey rectangle on the wall, check for near-black noise or bars inside the file, check
  that the projector's *Contrast* is not lowered below 1, or lower the projector's own black /
  brightness level and darken the room (a *Window* cut-out with *Feather* softens a noisy photo
  edge into the wall).
- **A file still being copied.** A photo that is only partly copied waits until it is all there
  (*This photo is not all there yet. lumap will try again when the copy has finished.*), and if a
  JPEG never gets its end after a minute unchanged, lumap shows the part that arrived. In a
  sequence such a frame is passed over, with the one before it held.
- **Frames of a sequence.** They play in the order you would count them (`frame2` before `frame10`). One
  with a side over 1920 pixels is shrunk to 1920, smoothly.
- **Kinds lumap cannot open.** HEIC, WebP, TIFF, BMP and AVIF pictures do not open yet: save them as JPEG
  or PNG.

## Content that cannot be shown

A file that is missing, will not open or stops in the middle never puts an error on the wall.
Its surface keeps the last good picture. If it has none, the surface is not drawn: what is
under it shows, or true black. A crossfade to it fades to nothing.

| What happened | On the wall | On your screen |
|---|---|---|
| The file is missing or will not open, or ffmpeg is not there | The last picture, or nothing | Which file, and why |
| A photo is still being copied (a half-copied PNG or JPEG) | The last picture, or nothing (after a minute unchanged, a JPEG without its end is shown anyway) | *This photo is not all there yet. lumap will try again when the copy has finished.* |
| A film stops in the middle | The last picture | The same |
| A film ends well before its length (a file cut short) | The last picture, or loops as set (no words on the wall) | Warning icon and *This film ends at ... of ...: the file looks cut off. Copy it again.* in Design and on the phone remote's trouble line |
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

`lumap render` draws the same as the wall and prints a warning for each file it could not open.

## Play, loop and speed

Films, sequences and generators can be paused, looped, sped up and started again. Together these are the
**transport**. Cues, OSC and MIDI can drive it too: `/source/<id>/play`, `/loop`, `/speed` and
`/restart`.
