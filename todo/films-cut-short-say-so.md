---
id: films-cut-short-say-so
title: A film that ends early says so, also when ffmpeg reports no fault
status: open
priority: 2
area: media
files: [crates/lumap-sources/src/video/mod.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

The first part is written (docs/plans/untested/films-cut-short-say-so.md): a film that ends clearly before its own
length says where, when it does not loop; an MP4, MOV, MKV or WebM file that is shorter than it says is told apart
when it is dropped and when it plays, looping or not. Said on the card, in the Library row and in the inspector.

Left:
- A looping film of another kind (AVI, FLV, WMV, MPEG-TS), or one whose file has its full size and an empty rest, starts
  over without a word: `-stream_loop` hides the end from lumap. Knowing it needs another run of ffprobe or ffmpeg (for
  example its last packets), so it is built and tested, never written first.
- A cut film whose file gives no length for its pictures and is none of those four kinds stays silent, as the length of
  the whole file may be that of a longer sound. MPEG-TS and a recording in pieces give the length that is left.
- The phone does not say it, nor does the check before going live (`preflight_files`): lumap-control's web was another
  crew's when this was written, and neither has a line for content that plays with a fault.

## Docs & ADRs to update

- `docs/design/media.md`, `docs/reference/troubleshooting.md`.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, worktree-agent-a77eb0bf1edd96317): Written 2026-12-22, not built or run: see docs/plans/untested/films-cut-short-say-so.md
