---
updated: 2026-12-30
related: [window.md, wall-sim.md, ../rig/projectors.md, ../rig/scan.md]
---
# Light up your wall

From opening lumap for the first time to something beautiful on your wall and a saved show, one
question a page.

Press **Light up my wall** on the welcome screen. It is the guided way to a first show, and takes
about five minutes. **Not now** is in the same corner on every page until the show is kept, **Back**
goes one page back, and **I need help** opens a few tips for the page you are on.

## Install lumap

Download [the Windows installer](https://github.com/tochi-mba/lumap/releases/latest/download/lumap-Setup.exe)
and run it. It installs for you only and does not ask for an administrator.

Your browser may stop the download first, because few people have downloaded this file yet. In Edge,
click the three dots next to the download, then "Keep", "Show more" and "Keep anyway". Chrome can
warn you too, and also lets you choose to download the file. If the browser says it found a virus or
a dangerous file, do not keep it.

### When Windows stops it

Windows stops the installer with a blue box:

1. The box says "Windows protected your PC", and its only button is "Don't run". Click the words
   "More info".

   ![The box, titled Windows protected your PC. The words More info, under the message, are marked: click there. The only button is Don't run.](../images/windows-warning-more-info.png)

2. The box now shows the name of the file and "Unknown publisher", and a second button.
   Click "Run anyway".

   ![The same box after More info. It names lumap-Setup.exe and an unknown publisher. A new button, Run anyway, is marked: click there. It is beside Don't run.](../images/windows-warning-run-anyway.png)

These are drawings; on your screen the box is blue. The box means that Windows does not know this
file yet. It does not say that something is wrong with it, and it does not say that nothing is. It
comes because the installer is not signed, and because few people have run it yet. A signature tells
Windows who made a program, it costs money, and lumap does not pay for one. The box is part of
Windows, and is called Microsoft Defender SmartScreen.

### Check the download

Every file has a fingerprint, called its SHA-256: 64 letters and digits that change when anything in
the file changes. Compare yours with the one lumap publishes.

1. Open [lumap's newest release on GitHub](https://github.com/tochi-mba/lumap/releases/latest).
   Under Assets, download the file whose name ends in `.exe.sha256` and open it with Notepad. The
   fingerprint is the long first word; after it comes the name of the file. That name has a version
   number in it, and yours may not: it is the same installer.
2. Click Start, type PowerShell and press Enter. Paste this command and press Enter. If you saved the
   installer somewhere else, change the folder in it.

   ```powershell
   Get-FileHash "$HOME\Downloads\lumap-Setup*.exe" | Format-List
   ```

3. Compare the long word after "Hash" with the long word in Notepad, from the first letter to the
   last. PowerShell writes capital letters and the file has small ones: that makes no difference. If
   you see more than one Hash, you have more than one lumap installer there; the line "Path" says
   which is which.

The same: your download arrived whole, and it is the file on that page. This does not prove who made
it, because the file and its fingerprint come from the same place. Not the same: do not run it. It
is not the file on that page: it may be damaged, changed, or from an older lumap. Delete it and
download it again from that page.

### There is no "More info" or no "Run anyway"

On a computer from work or school, the people who look after it can take "Run anyway" away. Ask
them, and do not try to get round it.

On some Windows 11 PCs a stricter part of Windows, Smart App Control, can stop lumap instead.
Windows has no way to let one program past it, so then lumap cannot run on that PC. Leave Smart App
Control on: it protects everything else on the PC too.

## Before you start

- One or more projectors, joined to the computer and switched on. You can also go through every
  page without one.
- A camera, if you have one: a webcam, or a phone that works as one. It is asked for when its page
  comes, and not before.
- Dim light helps the camera. Closed curtains are enough.

## Light

lumap puts a warm light on the projector. The welcome screen says which display that is before you
press, and it is never the one lumap is on. When the wall glows, press **Yes, it glows**.

- **No projector is there.** Plug it in, press the Windows key and `P` together, and choose
  *Extend*. While the projector shows the same as your screen, Windows gives lumap only one display.
  The page goes on by itself when the projector comes.
- **More than one display is free.** Press the one that is the projector, or **They are all
  projectors**. With multiple projectors, you can arrange them in
  [Stage view](../rig/stage-view.md) and hide the overlap seam with
  [Edge blending](../rig/edge-blending.md).
- **The wall stays dark.** **No light on my wall** says what to try, and **Try another display**
  moves the light when there is another.
- **You have no projector here.** **I have no projector here** goes on with the
  [practice wall](wall-sim.md). Plug in a projector later, and the page offers to light it up.

## Look

Point the camera at the light and press **Look at my wall**. Stripes run over the wall for about a
minute, and lumap learns where your things are. This is a [scan](../rig/scan.md) of the room. With
several cameras, lumap uses the one that sees the light best.

- **The camera has to be turned.** The page says which way, and goes on by itself once the light is
  well in the picture. **Good enough** goes on with it as it is.
- **The camera does not see the light, or something went wrong.** The page says why. Press **Look
  again**, or **Go on without a camera**.
- **There is no camera.** Drag the four corners of the light to where your wall ends. The light on
  the wall follows. On the keyboard, `Tab` goes to a corner and the arrow keys move it.

## Pick

Something plays on the wall at once. Press a picture to see another one there. After a scan you can
also press the name of a thing the camera found, such as a door, to play on that and nothing else.
**The whole wall** goes back.

Press **Keep this one**. The last page says the wall plays while lumap is open and how to see it
again tomorrow under *Recent shows*. Press **Play it on the wall now** to open the show with the
wall as it is, **Change things** to edit it in lumap, or **Pick another one** to go back.

## Where the show is

Your show is saved each time you press a picture, so nothing is lost if lumap closes. It is called
after the day, such as *Living room, 22 December*, and is in the `lumap` folder of your documents.
A show that is there already is never written over: a second one that day gets a 2 after its name.
If it cannot be saved there, what plays goes on and **Save it somewhere else** asks for a folder.

If you close lumap before you press **Keep this one**, the welcome screen offers **Go on lighting up
my wall**. **Not now** turns the projector off and goes back to where you were. A show that was
saved by then is kept.

## Doing it again

**Light up my wall** is in the **Menu**, in the command palette (`Ctrl+K`) and on the welcome screen
under *Set up my room*. It makes a new show, and asks first when the open one has changes that are
not saved.

To walk through every tab by hand from opening lumap to **GO**, see
[Your first show](first-show.md).
