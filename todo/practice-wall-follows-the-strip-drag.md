---
id: practice-wall-follows-the-strip-drag
title: The Practice wall follows a drag along the song strip while it is dragged
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/steps/beat_strip.rs, crates/lumap-session/src/state/cue_edits.rs]
depends: []
added: 2026-12-22
---
Split from storyboard-pill-names-the-song-part-and-keys on 2026-12-22. On the Storyboard a drag along the song strip brings the card under it into view; the picture on the Practice wall changes only when the drag is let go.

`Editor::scrub_preview_at` (crates/lumap-session/src/state/cue_edits.rs) is not the way: read from the code, it calls `put_cues_at`, which moves the real cues and their live values, and then pauses them. With a projector window open that moves the real wall, and it stops a running show. Only its own test calls it: delete it if the new way does not use it.

Wanted: a preview time of its own that only the Practice wall draws from, set in `strip` in crates/lumap-app/src/editor/panels/steps/beat_strip.rs while it is dragged and cleared when it is let go. The cues, the project values, the music and every projector window stay where they are. A drag must not start a decoder on every frame (the comment in `strip` says why the show moves on release).

UI/UX: the Practice wall shows the look of the moment under the pointer. While the show is locked live the strip does not scrub and says "Live: the wall follows the show".

Done looks like: a session test shows a drag changing the Practice picture with the running cues, the project and the music untouched and not paused; a UI test drags the strip and checks the same.

## Docs & ADRs to update

- docs/perform/cues.md and docs/perform/music.md (what a drag does before it is let go), CHANGELOG.md.
