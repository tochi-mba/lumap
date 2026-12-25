---
id: music-widgets-that-dance
title: Scopes, lyrics, breath and the record player answer the music
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/widget/media.rs]
depends: [widgets-drawn-for-the-wall]
added: 2026-12-22
---
The record is never told the song (always Side A, read), scopes are thin and one colour, lyrics hardly move. Exact numbers, file:line and pictures: library-audit-widgets-2026-12-21.md in the session notes (audit: 2 out of 5; still pictures seen, the UI only read). Wait for widgets-drawn-for-the-wall.

## Added 2026-12-22 (todo review: what is wanted in full, where it lives, UI/UX, done; read from the code, not run)

What is wanted, in plain words.
- The record player widget is never told which song plays: it always reads "Side A". Give it
  the song's title, and the cover on its label when there is one.
- The scopes (the wave and the bars of the music) are thin and one colour. Make them thick
  enough to read at 3 m and coloured by pitch or loudness.
- Lyrics hardly move. Make the line being sung stand out and the lines travel.
- "Breath" (the widget that swells with the music) is named in the title; the text above does
  not say what is wrong with it. Look at it first and write the fault here.
The numbers are in the audit notes named above, which are not in the repository; look at the
widgets' pictures again before changing them. The to-do says to wait for
`widgets-drawn-for-the-wall`, which is on the list, though `depends` does not name it.

Where it lives. `crates/lumap-sources/src/widget/media.rs`; the song that is playing comes
from `crates/lumap-sources/src/live_input/now_playing.rs` and, for lumap's own music, the
jukebox (`crates/lumap-sources/src/jukebox.rs`); the bands of the music are
`crates/lumap-sources/src/bands.rs`. The widgets' tiles are under "Live widgets" in the
Library (`crates/lumap-app/src/editor/panels/steps/content.rs`).

UI/UX.
- Where: Design workspace, Library tab, "Live widgets"; nothing new to press. A person
  notices that the record names the song and the scopes can be read from the sofa.
- No music: the record stands still and reads "Nothing playing"; scopes are a flat line, not
  an empty box.
- A title too long for the label is cut with "..." and scrolls slowly.
- Shows saved before keep their widgets, drawn the new way.
- Words to update: `docs/design/widgets.md`, `CHANGELOG.md`.

Safety and cost. These answer the beat, so they are the ones that can flash: no more than
three flashes a second over a quarter of the widget at any tempo, and no bars at full white.
8 ms a frame is the target with the widget on one surface at 1920x1080; state each widget's
draw time before and after.

Done looks like: a test tells the record a song through the way the app does and reads the
title off the drawn frame's state; a test that a scope's line is at least a set number of
pixels thick at 1080p and has more than one hue; a flash test on the scopes with a fast beat;
a UI test adds the widget from the Library.

## Docs & ADRs to update

docs/design/widgets.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs widgets-drawn-for-the-wall; added to depends.
