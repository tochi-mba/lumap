# Screens on surfaces: a plan

A plan, not a description of today's lumap. The wish: a screen on the door, another on the wall, used like a desk with
several monitors. Written on 2026-12-15. Every number is marked: *source* (linked), *sum* (worked out here) or
*guess*. **Nothing was measured:** lumap was open and the laptop's processor was at 100 % every time it was looked at, so
`screens-measure-the-delay` comes first.

## The verdict

- **A. A window or a screen you already have, on a surface: viable.** The ffmpeg that lumap ships can already do it
  (`gfxcapture`, checked in the installed copy). No new program, no administrator, no driver. You see it on the wall and
  work it on the laptop.
- **B. Extra screens you work on: viable with conditions.** Windows needs a display that exists. Two ways:
  1. **Behind the picture** (no driver, try this first): the projector already *is* a Windows display, and lumap's
     picture covers it. Let clicks fall through the picture, leave the picture out of the capture, and the
     desktop behind it becomes the screens. Each part is documented; nobody has tried them together here. *Guess* until
     `screens-behind-the-picture` is tried on the wall.
  2. **An extra-screen driver** the person installs themselves. It works for others, but today it cannot be turned off
     from lumap, and its faults can turn the real display black. lumap should recognise it, not ship it.
- **The limit for both:** one projector has the pixels of one monitor. Three screens on one 1920 x 1080 projector share
  those pixels. That suits a film, a map, lyrics, a recipe or a dashboard. It does not suit three desks of small text.

**Is it a widget? No.** A widget is something lumap draws itself, light on black, such as a timer. A screen is somebody else's
picture arriving live, like the camera and Spout. It belongs beside them under **Live input**, as a tile called
**Screen or window**. Searching the Library for "monitor", "display", "browser" or "widget" must find it. In the
show file it is a source of `kind = "screen"`.

## The ways, compared

| Way | Licence | Asks of the person | Delay, capture only | Risk | Choice |
| --- | --- | --- | --- | --- | --- |
| Bundled ffmpeg, `gfxcapture` ([since 8.1](https://github.com/FFmpeg/FFmpeg/blob/master/Changelog); lumap ships 8.1.3) | LGPL, a separate program | Nothing | 1 to 3 pictures, 17 to 50 ms (*guess*) | Low | **Take** |
| Bundled ffmpeg, `ddagrab` | The same | Nothing | Much the same (*guess*) | Whole displays only; a turned display [arrives unturned](https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/desktop-dup-api) | Fallback |
| Crate [`windows-capture` 2.0.1](https://github.com/NiiightmareXD/windows-capture) | MIT, kept up; its calls are safe Rust (read) | Nothing | One copy fewer (*guess*) | A new dependency, inside lumap's process | If ffmpeg is too slow |
| Picture straight to wgpu | - | Nothing | Lowest | `create_texture_from_hal` is `unsafe`, which lumap forbids | Reject |
| [Virtual Display Driver](https://github.com/VirtualDrivers/Virtual-Display-Driver) 26.12.3 | MIT, signed through SignPath | Administrator once; its own program | As for A | Medium, see below | Recognise |
| [parsec-vdd](https://github.com/nomi-san/parsec-vdd) | The wrapper is MIT. The driver is Parsec's: no permission to pass it on was found | Administrator once | As for A | Screens go about 1 s after its program stops asking | Reject |
| [SudoVDA](https://github.com/SudoMaker/SudoVDA) | MIT / CC0 | Trusting its own certificate | As for A | Last changed April 2025 | Reject |
| A driver of our own | Ours | Administrator once | As for A | An [EV certificate](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-attestation) for Microsoft's signature, [about 350 dollars a year](https://www.ssl.com/products/software-integrity/code-signing/ev/); C++ outside this repository, one to two months of a person's work (*guess*), then upkeep | Reject |
| HDMI dummy plug | - | About 10 dollars (*guess*) and a free port | As for A | One screen a plug; the laptop needs a second output | Mention in the guide |

**About the driver** (read in its guide, code and issues). It offers 1920 x 1080 up to 3840 x 2160 and sizes of your own; its
maintainer tested four at once. Its guide names no restart; whether Windows warns about the download is not known. It is
removed under Windows' *Installed apps* or in Device Manager. [Any program may command it](https://github.com/VirtualDrivers/Virtual-Display-Driver/blob/master/Virtual%20Display%20Driver%20%28HDR%29/MttVDD/Driver.cpp),
so lumap could set the number of screens without administrator rights, and so could anything else. The count cannot be zero,
every change restarts all its screens, and [taking screens away](https://github.com/VirtualDrivers/Virtual-Display-Driver/pull/533) is still a proposal. There are open
reports of [the real monitor staying black](https://github.com/VirtualDrivers/Virtual-Display-Driver/issues/531), one
on this laptop's Windows build (mended in its code, in no release yet), and of [trouble with several screens](https://github.com/VirtualDrivers/Virtual-Display-Driver/issues/490).
A repair for several screens shipped in 26.12.3 and was tested on Radeon, not on Intel. A managed laptop can
[refuse drivers](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings). No source was
found for or against anti-cheat programs: the guide should say "unknown". If lumap stops, these screens stay, with
their windows on them, where nobody can see them. That is why **Bring everything back** exists.

## What capture does, and what the person is told

| Case | What happens | lumap's answer |
| --- | --- | --- |
| Window covered by another | Still captured, but Chrome and Edge [stop drawing a fully covered page](https://chromium.googlesource.com/chromium/src/+/main/docs/windows_native_window_occlusion_tracking.md) | "Covered: a browser may stand still." **Keep it going** parks it behind the projector's picture |
| Window minimised | No new pictures | Last picture stays; "Minimised. **Open it again**" |
| Menus and drop-downs of one window | Separate windows, [left out by default](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscapturesession.includesecondarywindows) | Said once in the picker; a whole screen shows them |
| Window closed, display unplugged | ffmpeg ends | The surface fades to black in half a second; the card says which and offers **Choose again** |
| Copy-protected film | Usually black, [people report](https://obsproject.com/forum/threads/netflix-blocking-obs-studio-from-recording-video-and-sound-in-firefox-edge-and-chrome.150847/) | "Black? This film does not allow being shown this way." No trick is offered |
| Yellow frame | lumap asks for none; [Windows may draw it anyway](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscapturesession.isborderrequired) | It is on the laptop, not on the wall (to check) |
| HDR display | 8-bit capture [can look washed out](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture) | Say so; convert later if anybody has one |
| Scaling 125 % | Pixels arrive as drawn | Nothing to do |
| Lock, sleep | Not known | lumap covers every screen until you are back |

**Other systems.** macOS has ScreenCaptureKit, and ffmpeg's [`avfoundation`](https://ffmpeg.org/ffmpeg-devices.html#avfoundation) can film a display. It needs the Screen Recording
permission, which macOS [asks for again about monthly](https://tidbits.com/2024/08/19/apple-reduces-excessive-sequoia-permission-requests-shifts-to-monthly).
Linux: under Wayland the [ScreenCast portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.impl.portal.ScreenCast.html)
shows its own picker and hands over a PipeWire stream, which ffmpeg does not read by itself; X11 has `x11grab`. Both are
`planned` in `docs/platforms.json`; a show with screens opens there and says "Only on Windows for now".

## Delay, text, load

**Key to wall** (*guess*, from parts): keyboard [15 to 60 ms](https://inkandswitch.com/slow-software/), the program and Windows
17 to 33, capture 17 to 50, lumap's picture 17 to 33, projector [17 to 39](https://www.benq.com/en-us/knowledge-center/knowledge/benq-input-lag-and-gaming-projector-performance.html):
about 85 to 215 ms, of which lumap adds 35 to 85. People begin to notice near 100. In
[one study](https://hci.uni-regensburg.de/publications/effects_of_text_input_latency_on_performance_and_task_load_2024) 200 ms did not slow
copying but did hurt correcting. So: films, reading, clicking and short typing feel fine. Long writing and quick games belong
on the laptop, or on the projector without lumap.

**Text.** A capital should be at least 0.007 of the distance high ([an old rule of thumb](https://deepblue.lib.umich.edu/bitstream/handle/2027.42/790/78865.0001.001.pdf)). Windows text at 100 % has capitals
of about 8 pixels. On a 2 m wide picture from 1920 pixels, seen from 2.5 m, that asks for 200 % (*sum*). lumap knows the pixels
under a surface and their blur from the scan, so it says which it is: **Good for text**, **Large text only** or **Films and pictures only**.
The suggested size is the surface's own pixels, never more: extra ones are thrown away.

**Load.** Raw pictures through memory: 1920 x 1080 at 60 a second is 498 MB/s, at 30 it is 249, and 1280 x 720 at 30 is 111
(*sum*). The default is 30 a second, scaled on the graphics card to the pixels the surface has. A still
page sends almost nothing. Two or three screens should be bearable on this laptop (*guess*).

## The pointer

- **A:** you point on the laptop. The pointer is in the captured picture, so it shows on the wall too. lumap does not push
  clicks into other windows: many programs ignore them, and Windows [blocks them](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput)
  for programs run as administrator.
- **B, behind the picture:** the desktop is the projector's own picture, so door and wall lie side by side exactly as in the room and
  the pointer crosses the way it looks. The surface is bent and the desktop is not, so a second, unbent pointer may show a
  little off; that decides the trial.
- **B, driver:** Windows puts displays edge to edge. lumap works the order out from the surfaces, shows it, and changes it
  only on a press. **Find my pointer** rings it on the wall.
- **Phone** as a trackpad: realistic, full remote only. **Controller stick:** realistic. **A hand in the air:** only for big
  buttons, with a camera this late.

## What the person sees

```
Screens                                   [ Cover all ]   2 on the wall
+----------------------------+  Film          on  Wall         [Cover] [Take off]
|  the room, the surfaces    |     Films and pictures only. Moving, 30 a second
|  +------+   +-----------+  |  Music         on  Door         [Cover] [Take off]
|  | Music|   |   Film    |  |     Good for text. Covered: guests see black
|  +------+   +-----------+  |  Recipe        not on a surface [Put on...]
+----------------------------+     Its window is minimised.    [Open it again]
[ + Screen or window ]        [ Find my pointer ]   [ Bring everything back ]
```

1. **Add:** *+ Screen or window* opens a picker with small live pictures of windows and displays, drawn only while it is open.
   The surface it will go to is outlined on the canvas first; point at another to change it. *Put on Door* does it.
2. **Name:** the person's own word ("Film"). Window titles are never saved, logged or sent: they carry names and messages.
3. **Size:** *Whole window*, or draw a box on the small picture to show only a part. One capture feeds several surfaces.
4. **Arrange:** drag a screen onto a surface; the one that was there swaps. **Lost window:** *Bring it here* moves it to the laptop.
5. **Take off** stands where *Put on* stood, stops the capture and gives the surface back what it showed before.

## Dangers, and the rule for each

| Danger | Rule |
| --- | --- |
| Hall of mirrors | The projector's own display cannot be picked, and the picker says why. When the laptop's display is shown, lumap's own window is left out of the capture |
| Private things in front of guests | Windows first, whole displays second: a pop-up message is not in a window's picture. **Cover all** is one press on screen, key and phone. Anybody may cover; only the computer or the full remote uncovers |
| A show file that shows your screen | Impossible: the file says only "a screen called Film". Nothing is captured until somebody at this computer presses **Show it**, each time lumap is opened |
| Pictures that leave the computer | The guest's phone, the assistants and the companion's view see a plain card with the name. A film made through the camera does contain the wall, so recording says so first |
| Blackout, Go live, cues | Blackout wins. Go live lists every screen and whether it is covered. A cue may fade a screen in, but never uncover it |
| Another computer, a closed window | The surface is black, never magenta, and the card says what is missing |

## Build order

`screens-measure-the-delay`, `screens-capture-a-window`, `screens-on-a-surface` (useful from here), `screens-cover-in-one-press`,
`screens-card-for-several`, `screens-extra-displays`. `screens-behind-the-picture`, the trial that decides B, needs only the
first two and comes as early as somebody can stand at the wall. Extras marked as ideas:
`screens-a-piece-of-one`, `screens-film-lights-the-room`, `screens-phone-trackpad`, `screens-friends-phone`,
`screens-stay-between-shows`.
