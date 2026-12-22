---
updated: 2026-12-22
related: [../reference/project-file.md, ../reference/cli.md, ../reference/troubleshooting.md]
---
# Files, settings and updates

Where lumap keeps your shows and your settings, and how it keeps itself current.

## Show files

A show is one file whose name ends in `.lumap.toml`. It is plain text you can read: see
[The show file](../reference/project-file.md). Films and pictures stay beside it, and the show file
only says where they are. A show made with an older lumap is brought up to date when you open it;
`lumap migrate` writes the new form back to the file. `lumap validate` reports every broken reference or degenerate warp.

Opening a show never makes the window wait for its films and pictures. The show appears at once;
each film is looked at and each picture, GIF and folder of pictures is read in the background, and
its surface stays empty until it is ready, usually well under a second (a long GIF can take a few). A film or picture that cannot be opened is said in
the status line as soon as lumap knows. `lumap render` still waits for everything, so a render
always shows the whole show.

## Send a show to another computer

**Menu > Pack to send…** makes one new folder with your show and every picture, film, folder of
frames and song it plays, wherever they are on this computer. Copy that folder to the other
computer and open the show file in it.

1. Choose **Menu > Pack to send…**. The window says how many files go and how large they are, names
   each one that is missing, and lists what stays here. Nothing is written yet.
2. Tick *Include the room scan* if the other computer is for the same room. It is off to begin with: a scan
   is large and holds pictures of your room. Without it, what is drawn from the scan (room effects,
   room views) stays empty until the room is scanned there.
3. Press *Choose where and pack…* and pick a folder or a USB stick. *Stop* ends it part-way and
   removes what was written. When it is done, *Show in folder* opens it.

The pack is a copy, unsaved changes included. Your own show stays as it is and where it is, and nothing is ever written over: when there is a
`gala pack` already, the new one is `gala pack (2)`.

These do not go, and the window says so when your show has them:

- A file that is not there any more, or is on a network share or the web. The packed show still
  names it in its `media` folder, so you can put the file there yourself.
- Files lumap only finds by their full place on this computer: the photos, lists and calendars of
  widgets, the companion's own face, your own clock and controller sounds. Choose them again on the
  other computer.
- What belongs to this computer: a smart home access token and the like. Earlier versions,
  walkaround photos and the photos kept of a scan never go either.

Words you typed into widgets and the names you gave things do go. If lumap closes in the middle of packing, a
folder with `.packing-` in its name can be left; delete it. *Pack to send…* waits while an
automation is being tried.

On the command line, `lumap pack show.lumap.toml --out to-send` does the same, and packs nothing
when something is missing unless you add `--allow-missing`. See [Command line](../reference/cli.md).

## Earlier versions

lumap keeps older copies of your show by itself, so a show you broke is not lost. To go back:

1. Choose **Menu > Earlier versions…**. The newest is at the top, each with a picture, the day and
   time it is from, and what putting it back changes. *Played live* marks the ones that were on the
   wall. The same button stands beside *Recover* when lumap asks about unsaved work.
2. Press *Put this one back*.

What was open a moment before is kept as a version first; if that cannot be done, nothing is put
back and the window says why. *Undo putting it back*, or Undo later, brings it back too. The show's file
changes only when you save. A permission that is off now (the camera for the companion, say) stays
off until you turn it on yourself. During a show, and while a scan runs, nothing is put back.

A copy is made each time you save over the show, of what the file held before, and each time you go
live, of the show as it is played, unsaved changes too. Saving the same thing twice makes one copy.
lumap keeps the last 20, and after those one a day for 60 days: the one played live that day, or
else the show as that day began. Older ones are deleted, and only copies lumap made, under the names it gave them: one
you rename is yours and stays.

The copies are ordinary show files in `<show file>.history` beside the show, so they travel with it
on a USB stick when you copy that folder as well. Each picture is what the projectors show at rest, with
the surfaces outlined; cameras, shared windows and web pages are drawn as plain grey, and none is
opened for it. Films, pictures and room scans are not copied: a version uses the ones on your disk,
and says so when its room scan is gone. A film that is gone is named in the status bar once you put
the version back.
*Remove unused scans...* leaves alone every scan an earlier version names.

A copy holds what the show's file held, except what a show never carries: a smart home access
token, an address that says which home it is, and the safety alert sources. So it does hold other
web addresses, a password somebody wrote into an address in the file, the places and names in your widgets,
and anything you have taken out of the show since. Before you give the show's folder to somebody,
delete the `.history` folder from what you give them.

If you rename or move a show by hand, rename or move its `.history` folder with it, or the list is
empty. lumap keeps nothing in a `.history` that is a link to another folder.

Save As starts a new list for the new file. When you save over another show's file, that show is kept
first, and its versions stay in the list under *Of the show this file held before*.

If a copy cannot be made (a full disk, a folder lumap may not write in), your save still goes
through and the status bar says there may be nothing to go back to. `lumap migrate`,
`lumap import-mapping` and `lumap new --force` keep a copy too before they write over a show.

A show file that no longer opens at all: copy the newest file from its `.history` folder to
beside the show, and open that.
### A show from a newer lumap

A newer lumap can write settings that an older one does not know. Such a show opens, and the status
line names what this lumap does not know. Nothing is lost by opening it, only by saving over it, so
**Save** asks first:

- **Save as a copy…** puts your work in a new file and goes on there. The first file stays as it is,
  and a newer lumap opens it with everything in it.
- **Save and drop them** saves over the file without the parts it named.

During a show nothing asks: Save puts a copy beside the show and says where. What you change live is
not written into the first file by itself either; it stays in this window until you save. `lumap
migrate` wants a file of its own to write to (`--out`). Updating lumap is the other way out.

## Settings

Preferences live in `settings.toml` in the OS config directory (`%APPDATA%\lumap` on
Windows; `LUMAP_CONFIG_DIR` overrides): recent files, OSC port, MIDI port, OSC feedback
target, remote port, grid, snap, magnifier, edit-on-wall, autosave interval, ffmpeg path and whether to
skip the welcome screen. *Start with Windows* is not kept there but in Windows' own list of
start-up apps (see [Keep the room running](../ambient/after-a-restart.md)).

If a value in `settings.toml` cannot be read, only that setting goes back to lumap's own; every
other setting keeps its value, and the status line names the settings that went back. A bad
value inside a section, such as `[assistant]`, loses only that one key. Before lumap writes the
file again, it keeps the old one beside it as `settings.bad.toml`, then `settings.bad.2.toml`,
`settings.bad.3.toml` and so on, so a later problem never replaces an earlier copy; the newest
five copies are kept and older ones are removed. A list with one bad entry, such as `recent`,
loses only that entry, and the status line names it by its place, such as `recent[2]`. Letters
that are not UTF-8 (an old path written in another code page) lose only the setting or entry
they are in, and a byte-order mark at the start of the file is fine.

A setting that is missing because the file is older than the setting takes lumap's usual
value. A setting that is there but cannot be read takes the cautious choice instead, and the
status line says so: updates only offered, never fetched unasked; recording off (shows are
recorded only when you ask); the camera dot shown; the AI assistant off and asking before every
look, its limits at the lowest the settings offer; the phone remote off; OSC listening on this
computer only; and closing during a show asking first. When the day's Claude spending cannot be
read, the day counts as spent up to the daily limit, so nothing more is spent before midnight.

A file that was read but makes no sense as settings at all is kept aside whole the same way, and
lumap starts with its own settings on the cautious side, says so once, and writes them in its
place. A file the system will not let lumap open (an antivirus or a backup holding it, say) is
tried again for about a second; if it still cannot be opened, lumap uses the cautious settings
for that run only, leaves the file exactly as it is and saves nothing over it, so the next start
reads it again. The same goes for a file whose copy could not be kept.

## One lumap at a time

Only one lumap editor or show runs on a computer at a time, so two of them never fight over the
projector windows, the ports, the autosave or the settings. If lumap is already open (for
example it started with Windows and then somebody opened it from the Start menu), the second
one says "lumap is open already on this computer, so this second one has closed" and closes:
use the window that is open. A start by hand says it in a message box; a start nobody is
watching (`lumap --lab`, `lumap show --start-up`) says it only in the log and closes at once,
so a script or an agent is never left waiting for a click.

lumap knows by a lock that the open one holds on `lumap.lock`
beside `settings.toml`; the system lets go of it when that lumap ends, even if it crashed, so a
file left behind never stops lumap from starting. When lumap starts itself again after the
graphics card stopped answering, the new one waits up to 20 seconds for the old one to finish
closing. If the old one is still stuck after that, the new one starts anyway and takes the lock
within a tenth of a second of the old one ending, so a later start by hand is still turned away.
The commands that open no window, such as `lumap render`, `validate`, `migrate` and
`new`, run beside an open editor. A lumap started with a different `LUMAP_CONFIG_DIR` counts as
a lumap of its own.

Double-clicking a show file (`.lumap.toml`) while lumap is open opens that show in the lumap
that is open, and its window comes forward; the second one closes without a word. The show
opens just as it would from *Menu ▸ Open…*, so if the show that is open has unsaved changes you
are asked first. While a show is running or a projector window is open, nothing is opened and
the second one says "lumap is open already on this computer and a show is running in it, so
your show was not opened and this second one has closed." If the open lumap is waiting for you
to answer a question in its window (save your changes first, say), it comes forward with that
question and opens nothing, and the second one says "lumap is open already on this computer
and is waiting for you to answer a question in its window, so your show was not opened and
this second one has closed." If the open lumap does not answer
within a few seconds, the second one says lumap is open already, as above. The two talk only
inside this computer, through a port on the loopback address and a key in the file
`lumap.hand-over` beside `settings.toml` that only your user account can read, so another
user of the computer or a web page cannot make lumap open anything; only an existing
`.lumap.toml` file on this computer or a mapped drive is ever opened this way, never one given
as a network path such as `\\server\share`. On Windows, a lumap whose settings folder is outside
your user folder (a `LUMAP_CONFIG_DIR` on a shared drive) does not take shows from a second
start at all, as others might read that key there.

*Show the start page when lumap opens* decides whether you see the welcome screen first or go straight
to the editor.

## Larger text and screen readers

*Text size* in *Menu ▸ Settings…*, also at the bottom of the welcome page, is *Normal*, *Large* or
*Larger*. It changes lumap's own windows; the picture on the wall stays as it is. Every control has
a name that a screen reader (Narrator on Windows) can read.

In Settings, choose Compact or Comfortable under Row spacing. Comfortable gives controls more
room without changing the size of the projected image. Turn on Reduce motion to keep the
library previews still and stop interface transitions. The show keeps playing.

## Where ffmpeg comes from

Video needs `ffmpeg` and `ffprobe`. lumap looks, in order, at the ffmpeg path in the settings
(the `LUMAP_FFMPEG` environment variable; `LUMAP_FFPROBE` names ffprobe separately), then at
`ffmpeg\ffmpeg.exe` or `ffmpeg.exe` beside its own executable (the copy the Windows installer
ships), then at the PATH. The show inspector says which one is in use. The bundled copy is an
LGPL build; its licence and origin are in `ffmpeg\LICENSE.txt` and `ffmpeg\VERSION.txt` next
to it.

To use a copy of your own, open *Menu ▸ Settings…* and type its place in *ffmpeg path*, or press *Browse…*
beside it (a screen reader says *Browse ffmpeg path*).

## Updates

Once a day, and never while show mode is on or an output window is open, lumap asks GitHub
whether a newer release exists. *Updates* under *Menu ▸ Settings… ▸ Keeping lumap current*
decides what happens next: *Download automatically* (the default) fetches the installer in the
background and offers *Install and restart* once lumap has checked that the download is complete and
undamaged; *Notify only* shows a line in the status bar and downloads only when asked; *Off
(manual only)* never looks by itself. *Check for updates* asks at once. Installing always asks: lumap saves, closes, the installer replaces it and opens it
again. Because it closes lumap, *Install and restart* is greyed out while show mode is on, while
a recording runs or while a projector window is open, and resting the pointer on it says which;
it waits even when the room's ambient scene has been idling long enough for lumap to fetch the
update. Later keeps the offer quiet for a day; Skip never offers that version again. Developer
builds (any version that is not `x.y.z`) do not update. Downloads live in
`%LOCALAPPDATA%\lumap\updates`.

lumap only downloads over https, only from the releases of lumap's own GitHub repository, and
gives up on a download that is far too large or takes too long. The check it makes is a SHA-256
hash: each release carries a `.sha256` file beside its installer, and lumap compares the
installer it saved with it. Because that file comes from the same release as the installer, a
match proves the download arrived whole and is the file that release lists; it does not prove
who made the release. The installer is not signed, so your trust rests on GitHub and on the
lumap repository itself.
