---
updated: 2026-12-22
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

### When Windows stops it

The installer is not signed: that takes a paid certificate, and lumap has none. So Windows does not
know who made it, and stops it before it opens (Windows calls this SmartScreen).

1. A blue box says "Windows protected your PC". The only button is "Don't run".
2. Click the words "More info" in that box. It now names the file and says "Unknown publisher".
3. A second button appears: click "Run anyway". The installer opens.

These are Microsoft's words, and a newer Windows may say them a little differently. Leave Windows'
protection and your antivirus on: this lets one file through and changes nothing else. If there is
no "Run anyway", that computer does not allow it, as with some from a school or a company, and
lumap cannot be installed there this way.

### Check the download

You can do this before you run it. Each release has a small text file with the installer's
checksum: 64 letters and digits worked out from the installer, which change when the file does.

1. Open [the release page](https://github.com/tochi-mba/lumap/releases/latest) and download the file
   whose name starts with `lumap-Setup-` and ends in `.exe.sha256`. Open it with Notepad.
2. Open PowerShell from the Start menu, paste this line and press `Enter`. If the installer is not in
   your Downloads folder, write where it is instead.

   ```powershell
   Get-FileHash "$HOME\Downloads\lumap-Setup*.exe" | Format-List
   ```

3. Compare the line that starts with `Hash` with the 64 letters and digits in Notepad. Capitals and
   small letters count as the same.

When they are the same, you have the file that is on the release page, whole and unchanged. It does
not prove who made it, because both come from that page. When they differ, do not run the file. Delete
it, download it again from the release page and compare once more: an older download also differs once
there is a newer release.

## Before you start

- A projector, joined to the computer and switched on. You can also go through every page without
  one.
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
  projectors**.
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

Press **Keep this one**, then **Open my show**. The editor opens on it, with the wall as it is.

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
