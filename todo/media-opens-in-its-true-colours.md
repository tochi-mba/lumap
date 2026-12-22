---
id: media-opens-in-its-true-colours
title: Photos, films and folders open in their true colours and right order
status: open
priority: 1
area: sources
files: [crates/lumap-sources/src/sequence.rs]
depends: []
added: 2026-12-21
---
iPhone photos (Display P3) and films with no colour tags come out in the wrong colours; HDR films at half their light; a frame folder plays 1, 10, 11, 2; VP9 films lose their transparency; a half-copied photo shows grey with no word; a film whose file vanished never comes back; WebP and HEIC say only 'unsupported'. Dark photos show the projector's grey rectangle. The numbers and maths are in library-audit-media-2026-12-21.md in the session notes (audit of 2026-12-21: 2 out of 5).

## Docs & ADRs to update

docs/design/media.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/media-colours at 578a50a2 in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example media_look; test media in the lead scratchpad folder m), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. probe.rs conflicts on merge: keep both sides.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
