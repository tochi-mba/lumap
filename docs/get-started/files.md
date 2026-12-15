---
updated: 2026-12-15
related: [../reference/project-file.md, ../reference/troubleshooting.md]
---
# Files, settings and updates

Where lumap keeps your shows and your settings, and how it keeps itself current.

## Show files

Projects are TOML with a `schema_version`; older files are migrated on load and
`lumap migrate` rewrites them. Media paths are stored relative to the project file when
possible. `lumap validate` reports every broken reference or degenerate warp.

## Settings

Preferences live in `settings.toml` in the OS config directory (`%APPDATA%\lumap` on
Windows; `LUMAP_CONFIG_DIR` overrides): recent files, OSC port, MIDI port, OSC feedback
target, remote port, grid, snap, edit-on-wall, autosave interval, ffmpeg path and whether to
skip the welcome screen. *Start with Windows* is not kept there but in Windows' own list of
start-up apps (see [Keep the room running](../ambient/after-a-restart.md)).

## Larger text and screen readers

*Text size* in *Menu ▸ Settings…*, also at the bottom of the welcome page, is *Normal*, *Large* or
*Larger*. It changes lumap's own windows; the picture on the wall stays as it is. Every control has
a name that a screen reader (Narrator on Windows) can read.

## Where ffmpeg comes from

Video needs `ffmpeg` and `ffprobe`. lumap looks, in order, at the ffmpeg path in the settings
(the `LUMAP_FFMPEG` environment variable; `LUMAP_FFPROBE` names ffprobe separately), then at
`ffmpeg\ffmpeg.exe` or `ffmpeg.exe` beside its own executable (the copy the Windows installer
ships), then at the PATH. The show inspector says which one is in use. The bundled copy is an
LGPL build; its licence and origin are in `ffmpeg\LICENSE.txt` and `ffmpeg\VERSION.txt` next
to it.

## Updates

Once a day, and never while show mode is on or an output window is open, lumap asks GitHub
whether a newer release exists. *Updates* under *Menu ▸ Settings… ▸ Keeping lumap current*
decides what happens next: *Download automatically* (the default) fetches the installer in the
background and offers *Install and restart* once it has been checked against the release's
SHA-256; *Notify only* shows a line in the status bar and downloads only when asked; *Off
(manual only)* never looks by itself. *Check for updates* asks at once. Installing always asks: lumap saves, closes, the installer replaces it and opens it
again. Later keeps the offer quiet for a day; Skip never offers that version again. Developer
builds (any version that is not `x.y.z`) do not update. Downloads live in
`%LOCALAPPDATA%\lumap\updates`.
