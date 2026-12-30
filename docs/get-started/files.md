---
updated: 2026-12-30
related: [../reference/project-file.md, ../reference/troubleshooting.md]
---
# Files, settings and updates

Where your show is kept, how to get an older one back, and what lumap keeps about itself.

## Show files

Your show is one file, in the folder you choose when you save it. Its name ends in `.lumap.toml`.
To open it again, choose **Menu > Open…** or pick it under *Recent shows*, or double-click the file.

The show file remembers your projectors, your surfaces and what plays on them. It does not hold
your films and pictures: those stay where they are on your disk, and the show file only says
where. So to take a show to another computer, copy the films and pictures as well.

A show appears at once when you open it. Its films and pictures come a moment later, and a surface
stays empty until its own is ready. If one cannot be opened, the status bar at the bottom says
which.

A show made with an older lumap is brought up to date when you open it. You can read what is inside
the file, or change it by hand: see [The show file](../reference/project-file.md).

## Earlier versions

lumap keeps older copies of your show by itself, so a show you broke is not lost. To go back:

1. Choose **Menu > Earlier versions…**. The newest is at the top. Each has a picture, the day and
   time it is from, and what putting it back changes. *Played live* marks the ones that were on the
   wall. The same button stands beside *Recover* when lumap asks about unsaved work.
2. Press *Put this one back*.

What was open a moment before is kept as a version first. If that cannot be done, nothing is put
back and the window says why. *Undo putting it back*, or Undo later, brings it back too. The show's
file changes only when you save. During a show, and while a scan runs, nothing is put back.

If a show file no longer opens at all, copy the newest file from the `.history` folder beside it to
the folder the show is in, and open that copy.

### When a copy is made

lumap makes a copy each time you save over the show, of what the file held before, and each time you
go live, of the show as it is played. Saving the same thing twice makes one copy. It keeps the last
20, and after those one a day for 60 days. Older ones are deleted, but never one you have renamed.

If a copy cannot be made (the disk is full, say), your save still goes through and the status bar
says there may be nothing to go back to. `lumap migrate`, `lumap import-mapping` and
`lumap new --force` keep a copy too before they write over a show.

### Where the copies are

They are ordinary show files in `<show file>.history`, a folder beside the show. If you rename or
move a show by hand, rename or move that folder with it, or the list is empty.

- Films, pictures and room scans are not copied. A version uses the ones on your disk and says so
  when its room scan is gone. *Remove unused scans...* leaves alone every scan an earlier version
  names.
- *Save as…* starts a new list for the new file. When you save over another show's file, that show is
  kept first, and stays in the list under *Of the show this file held before*.
- A permission that is off now (the camera for the companion, say) stays off until you turn it on
  yourself.

Before you give the show's folder to somebody, delete the `.history` folder from what you give
them. The copies hold web addresses, a password written into an address, the places and names in
your widgets, and things you have taken out of the show since. They never hold a smart home access
token, an address that says which home it is, or where safety alerts come from.

### A show from a newer lumap

A newer lumap can write settings that an older one does not know. Such a show opens, and the status
bar names what this lumap does not know. Nothing is lost by opening it, only by saving over it, so
*Save* asks first:

- **Save as a copy…** puts your work in a new file and goes on there. The first file stays as it is,
  and a newer lumap opens it with everything in it.
- **Save and drop them** saves over the file without the parts it named.

During a show nothing asks: *Save* puts a copy beside the show and says where. `lumap migrate` wants
a file of its own to write to (`--out`). Updating lumap is the other way out.

## Settings

**Menu > Settings…** holds what is yours and not the show's:

| Setting | What it does |
|---|---|
| *Show the start page when lumap opens* | Whether you see the welcome screen first or go straight to the editor |
| *Allow closing while a show is running* | Whether lumap asks before it closes during a show |
| *Text size*, *Row spacing*, *Reduce motion* | How easy lumap is to read, see [Larger text](#larger-text-and-screen-readers) |
| *ffmpeg path* | Which copy of ffmpeg plays your films, see [Where ffmpeg comes from](#where-ffmpeg-comes-from) |
| *Updates* | Whether lumap fetches new versions, see [Updates](#updates) |

lumap can also start by itself with the computer: see
[Keep the room running](../ambient/after-a-restart.md).

## Larger text and screen readers

*Text size* in **Menu > Settings…**, also at the bottom of the welcome screen, is *Normal*, *Large* or
*Larger*. It changes lumap's own windows; the picture on the wall stays as it is. Every control has
a name that a screen reader (Narrator on Windows) can read.

Under *Row spacing*, *Comfortable* gives controls more room than *Compact*. Tick *Reduce motion* to
keep the library previews still and stop the panels from sliding. The show keeps playing.

## Where ffmpeg comes from

ffmpeg is the free program lumap uses to play films. Songs, cameras and recording need it too. The
Windows installer puts a copy beside lumap, so there is nothing to do.

**Settings > Video** says whether lumap found it and which copy is in use: *ffmpeg found (bundled with
lumap): video plays.* or *ffmpeg not found: video cannot play.* To use a copy of your own, type its
place in *ffmpeg path*, or press *Browse…* beside it.

lumap looks in this order:

1. the *ffmpeg path* setting, or the `LUMAP_FFMPEG` environment variable (`LUMAP_FFPROBE` names
   ffprobe, the part that reads a film's length and size);
2. `ffmpeg\ffmpeg.exe`, then `ffmpeg.exe`, beside lumap;
3. the PATH, the list of folders where Windows looks for programs.

The licence of the copy that comes with lumap is in `ffmpeg\LICENSE.txt`, and where it is from is in
`ffmpeg\VERSION.txt`. lumap's own licence and third-party notices ship alongside the program as
`LICENSE.md`, `NOTICE.md`, and `THIRD-PARTY-LICENCES.txt`.

## Untrusted shows and consent

A show file someone sends you never enables risky permissions by itself. Camera access for the AI
Companion, microphone access, weather internet fetch, widget files outside the show folder, and
external game hand-tracking ports (including loopback addresses) stay off until you approve them
on this computer. See [Agreed to on this computer](../rig/camera.md#agreed-to-on-this-computer-for-this-show).

## Updates

Once a day lumap asks GitHub, where it is published, whether a newer version exists. It does not ask
while a show runs or a projector window is open, unless the wall has only shown its ambient scene
for a while. *Updates*, under **Settings > Keeping lumap current**, decides what happens next:

- *Download automatically* (the default) fetches the installer in the background, and then offers
  *Install and restart*.
- *Notify only* shows a line in the status bar and downloads only when you press *Download*.
- *Off (manual only)* never looks by itself.

*Check for updates*, there and in **Menu**, asks at once. *Later* keeps the offer quiet for a day.
*Skip* leaves that version out until you press *Check for updates*.

Installing always asks. lumap saves, closes, the installer replaces it and lumap opens again. That is
why *Install and restart* is greyed out during a show, while a recording runs and while a projector
window is open; rest the pointer on it to see which.

lumap downloads only from its own releases on GitHub, over https, into
`%LOCALAPPDATA%\lumap\updates`. It refuses to downgrade to an older version than the one installed
and checks each installer against the SHA-256 file that comes with the release, which proves that
the download arrived whole. It does not prove who made it: the installer is not signed, so your trust
rests on GitHub and on the lumap repository. A version somebody built from the source with a number
that is not `x.y.z` does not update.

## One lumap at a time

Only one lumap runs on a computer at a time, so two never fight over the projectors. If you start a
second one, it says *lumap is open already on this computer, so this second one has closed*. Use the
window that is open.

Double-click a show file while lumap is open and the open lumap comes forward and opens it. You are
asked first about unsaved changes. While a show runs or a projector window is open, or while lumap
waits for your answer to a question, the show is not opened and a message says why. A show given as a
network path, such as `\\server\share`, is never opened this way: use **Menu > Open…**.

The commands that open no window (`lumap render`, `validate`, `migrate`, `new`) run beside an open
lumap. A lumap started with another `LUMAP_CONFIG_DIR` counts as one of its own, and on Windows takes
no show from a double-click when that folder is outside your user folder.

## The settings file

You never need this file, but it is there: `settings.toml` in `%APPDATA%\lumap` on Windows
(`LUMAP_CONFIG_DIR` names another folder).

- A value that cannot be read goes back alone. The other settings keep theirs, and the status bar
  names the ones that went back. The old file is kept beside it first, as `settings.bad.toml`, then
  `settings.bad.2.toml` and so on, the newest five.
- Where a wrong guess could cost you something, lumap takes the careful choice: updates are only
  offered, recording is off, the camera dot shows, the Co-Pilot is off, the phone remote is off, OSC
  listens on this computer only, and closing during a show asks first. When the day's Claude spending
  cannot be read, nothing more is spent before midnight.
- A file that makes no sense at all is kept aside whole the same way, and lumap starts on the
  careful side.
- A file another program is holding (a virus scanner or a backup, say) is tried again for about a
  second. If it still cannot be opened, lumap uses the careful settings for that run and writes
  nothing over the file, so the next start reads it again.
- Each room's saved ambient scene lives in `rooms\<id>\ambient-room.toml` inside the same folder
  (shows without a `room` id use `default`). An older single `ambient-room.toml` is copied once
  into `rooms\default\ambient-room.toml` and kept beside `settings.toml` as a backup copy. Opening
  a show never merges another show's pins, followers, surfaces, or ambient scene into it.

## Safety copies when a folder cannot be written

While you work, lumap keeps a safety copy beside your show as `<name>.autosave`.

- If the show's folder cannot be written (read-only, unplugged drive, or full disk), lumap does
  not retry every frame. It waits 5 seconds, then 10, 20, 40, and so on up to 5 minutes, and
  keeps the safety copy in lumap's own folder (`%APPDATA%\lumap\autosave-fallback` on Windows).
- lumap shows one notice with *Save somewhere else...* and *Try again*. During a live show, no
  card covers the lock bar: only a small mark appears on the status line, and the notice waits
  until the show ends.
- When saving to the show's folder works again, the notice clears by itself and the status line
  says *Safety copy saved*.
- If you press *Save* while another program (often OneDrive or a virus scanner) holds the file
  open, lumap tries three more times over about a second before telling you to wait or save
  somewhere else.
- If you open a safety copy from `autosave-fallback` while the show's folder is away, lumap never
  writes over the copy you opened or any older copy. New edits are autosaved to a new file beside it
  in `autosave-fallback`, and the status line names that folder. *Save* asks you to use *Save As*;
  once *Save As* writes and flushes the file you chose, only the new safety copy is removed. If
  `autosave-fallback` cannot be written either, lumap warns once, keeps saying so in the status
  line, and asks before closing.

| What happened during a playlist | Where live rig changes are kept | What happens when you close or reopen |
|---|---|---|
| Show folder cannot be written | In memory and in lumap's safety copy folder | Tried again when the show ends; closing warns if still unwritten |
| Show folder is away or unplugged | In memory and in lumap's safety copy folder | Draw loop skips the dead folder; a missing-show notice names the safety copy |
| lumap's own folder also cannot be written | In memory only | Never claims a safety copy exists; closing warns before you lose them |
| lumap closed from a live show | Flushed once per waiting show (one read each) | Shows that still fail stay listed and warn before closing |
| Power cut | In lumap's safety copy folder | Offered for recovery on the next start |

## Pack a show to send

To move a show and its media to another computer from the command line, run:

```
lumap pack my-show.lumap.toml -o my-show-pack
```

- Add `--zip` to write one `.zip` file (uncompressed STORE entries) instead of a folder.
- Add `--with-scan` to include room scan folders (off by default because scans are large).
- Every copied picture, video, frame folder, song, and scan is rewritten to a relative path
  (`media/...`, `scans/...`) inside the pack; the open show file is never changed.
- Existing output names are never overwritten: lumap adds ` (2)`, ` (3)`, and so on.
- When any referenced file is missing, `lumap pack` prints which files were left out and exits
  with code 1 unless `--allow-missing` is given.

## Working with git

If you keep a show folder in git:

- Ignore lumap's side files beside the show: `<name>.autosave`, `<name>.history/`, and
  `.tmp-*` / `.*.tmp` temporary files created during atomic saves.
- Saving rewrites the TOML file cleanly, so hand-written comments are dropped, and opening an
  older show format migrates it up to the current schema automatically.

A `.gitignore` for a show folder:

```gitignore
*.autosave
*.other.autosave
*.history/
.*.tmp
.tmp-*
```
