---
id: paste-a-picture-on-linux
title: A picture or files copied in another program paste onto a surface on Linux
status: untested
priority: 3
area: media
gear: [laptop-only]
session: laptop-5min
todos: [paste-files-on-linux-and-mac]
added: 2026-12-22
last_tested: ""
---

Takes about 10 minutes on a computer that runs Linux. Do it once on a Wayland desktop and once on
an X11 one (`echo $XDG_SESSION_TYPE` says which you are on).

## Setup

- A show with one surface, selected, and in a folder one photo whose name has a space and an
  accented letter in it.
- The package `wl-clipboard` (Wayland) or `xclip` (X11) not installed yet.

## Steps to try

1. Copy the photo in the folder window, click the surface in lumap and press `Ctrl+V`. *See:* a
   sentence that names the package to install. The surface stays as it was.
2. Install the package and press `Ctrl+V` again, without starting lumap again. *See:* the photo.
3. Copy two films at once and paste. *See:* what dropping two films does.
4. In a web browser choose *Copy image* on a picture and paste. *See:* the picture, and a new file
   in the folder `pasted` beside the show.
5. Copy a line of text and paste. *See:* "There is no picture or file to paste. Copy one first."
6. Copy a file on a network address in the folder window (`smb://` or `sftp://`) and paste.

## What good looks like

- The picture is on the surface within a second or two, and `Ctrl+Z` takes it off again.
- Every refusal says what to do next. Nothing on the wall changes when a paste is refused.

## What a fail looks like, and what to note

- Nothing happens, "Pasting what you copied..." stays, or a window opens for a moment.
- Note: the desktop (GNOME, KDE, Sway) and its version, Wayland or X11, the program copied from,
  the status line, and what `wl-paste --list-types` or
  `xclip -selection clipboard -o -t TARGETS` prints.

## Edge cases to poke

- On GNOME with Wayland, paste with a projector window open: `wl-paste` may take the focus for a
  moment there. The projector's picture must not blink or show anything else.
- Copy a very big picture, and close the program it was copied from before you paste.

## Back to normal

- `Ctrl+Z` until the surface is empty again. Delete the folder `pasted`.

## Where this stands

- Written on 2026-12-22 without a real clipboard: the tests feed lumap what the two programs are
  expected to print. The Mac is not on this card, because lumap is not released for it yet.
