---
updated: 2026-12-21
related: [library.md, screens.md, ../get-started/files.md]
---
# Images, video and other content

Add your own files, and know every kind of content lumap has.

*Add media…* opens a file dialog; *Add frame folder…* (also in the Library's *+ Add* ▸
*Advanced*, beside *Spout receiver*) adds a numbered image sequence; or drop files anywhere on
the window. What *+ Add* makes goes on the selected surfaces; with none selected the status
line says to drag it onto one. The Library's *All* view opens on its first category of looks:
*Show every look* unfolds the rest, and a search shows every match. A dropped song (mp3, wav, flac, m4a, ogg and the other audio
files) is not content: it joins the show's music, and lumap opens Perform on the Music card.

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

| Kind | Notes |
|---|---|
| Test pattern | Grid, bars, checker, ramp. The grid has a crosshair and a circle to reveal aspect errors: it is drawn at the shape of the surface that shows it, so the circle is round on the wall when the surface is mapped true |
| Solid | Colour with alpha |
| Image | PNG, JPEG. A phone photo stands the way it was taken (its EXIF direction), and its thumbnail matches. A photo saved in Display P3 (iPhones do), Adobe RGB or another wide colour space is shown in the right colours for a projector, from the colour profile in the file; colours stronger than a projector's are shown as strong as it can. A photo that is only partly copied is refused: copy it again. HEIC, WebP, TIFF, BMP and AVIF pictures do not open yet: save them as JPEG or PNG. A photo longer than 4096 pixels on its longest side is shrunk to 4096 on that side, keeping its shape. A still photo of up to 256 megapixels opens, so the 108 and 200 megapixel photos of today's phones do (it is shrunk to 4096 straight after it is read, and a 200 megapixel photo needs about 600 MB for that moment); a GIF or a sequence frame may have up to 100 megapixels, because its frames add up. Anything bigger is refused before it is decoded, with a sentence saying it is too big to open, so a huge file cannot use up the computer's memory. A photo added or changed during a show opens in the background: the surface keeps what it showed until the photo is ready, and a file that will not open shows magenta and is tried again after 2, 4 and then every 8 seconds |
| Video | Any format `ffmpeg` decodes. A film of 720 lines or more (or 1280 wide) that does not say how its colours are stored is read as BT.709, as video players do. An HDR film (iPhone, HDR10) is brought to the projector's range with its white near full white. A VP8 or VP9 WebM with a transparent background stays transparent. A film that stops because its file went away or its decoder was ended keeps its last picture and is tried again after 2, 4 and then every 8 seconds, coming back where its clock is. The installer bundles ffmpeg; see [Where ffmpeg comes from](../get-started/files.md#where-ffmpeg-comes-from) |
| Sequence | Folder of numbered PNG/JPEG frames, or a GIF, with a frame rate. Frames play in the order you would count them (`frame2` before `frame10`), and one with a side over 1920 pixels is shrunk to 1920. A frame that is still being copied is passed over, with the one before it held. A GIF, or a folder loaded whole, keeps at most 1 GB of frames; later frames are left out and the log says so. One opened with a show, or added or changed during one, is read in the background like a photo: its surface keeps what it showed until it is ready, and one that will not open shows magenta |
| Generator | 63 patterns in nine groups, speed and tint: **Scenes** (painted rooms, windows and alcoves), **Illusions** (optical illusions tuned for a wall), **Edges** (edge chase, outline, scan, somebody's in there), **Facade** (bricks, windows, blocks, wireframe, topographic contours, Bauhaus grid, sun shafts, window light, CRT phosphor, kinetic moire), **Nature** (water, fire, aurora, stars, hearth embers, solar nebula, ink flow), **Party** (disco, kaleidoscope, Lissajous laser), **Romance** (hearts, candle), **Seasonal** (cherry blossom drift, autumn lanterns, frost crystal), **Classic** (plasma, noise, colour cycle, strobe, radar, grid pulse). With `audio_reactive = true` (`/source/<id>/audio_reactive`, off when not given) a generator moves with the songs and ambient sounds that play: the Lissajous laser's rays, the embers' sparks and the seasonal and architectural looks answer each beat in their own way, every other pattern dims a little between beats and comes back to full on each one; nothing changes while nothing plays, and the looks answer at most three beats a second. What a pattern does not light is true black, so the projector throws nothing there. A pattern is drawn at the shape of the surface that shows it; a scene painted from a tall photograph keeps the photograph's shape. The strobe flashes 2.5 times a second at speed 1; above 3 flashes a second (speed over 1.2) the inspector and `lumap validate` warn, because that can trigger seizures in people with photosensitive epilepsy |
| Spout | Windows builds: any Spout sender by name (empty = the active sender) |
| Room view | Other content laid over the camera's picture of the room, each scanned projector showing its share; see [Design on the room](design-on-the-room.md) |
| Room edges | The room's edges from a projector's scan, in camera space, as content for a room view |
| Camera | The live picture of the show's camera; see [The camera as content](camera-as-content.md) |
| Screen or window | Live application window or whole display on Windows with one-press **Cover all** privacy; see [Screens and windows](screens.md) |
| Room, Paint | Room effects and painting with light or a hand; see [Room effects](room-effects.md) |
| Clock, Notifications, Notice glow, Device status, Now playing, Widget | Live panels; see [Widgets](widgets.md) |
| Pet, Illusion | A creature that walks the room and 3D illusions; see [Mote and 3D illusions](creatures-and-illusions.md) |

## Play, loop and speed

Video, sequences and generators share a **transport**: play/pause, loop, speed, restart. They
are also parameters (`/source/<id>/play`, `/loop`, `/speed`, `/restart`) so cues, OSC and MIDI
drive them.
