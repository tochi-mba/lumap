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

## Added 2026-12-22 (todo review: what is wanted in full, where it lives, UI/UX, done; read from the code, not run)

What is wanted, one fault at a time, so a session without the audit notes can act:
1. iPhone photos (Display P3) and films with no colour tags are shown in the wrong colours:
   read the picture's own colour description and turn it to the projector's.
2. HDR films come out at half their light: map them down properly.
3. A folder of numbered frames plays 1, 10, 11, 2: sort by number, not by letters.
4. VP9 films lose their transparency.
5. A half-copied photo shows grey and says nothing; a film whose file vanished never comes
   back; WebP and HEIC say only "unsupported".
6. A dark photo shows the projector's grey rectangle round it.
The numbers are in the audit notes named above, which are not in the repository; where they
are missing, measure again with a made-up file per fault.

Where it lives. `crates/lumap-sources/src/sequence.rs` (the frame folder),
`crates/lumap-sources/src/video/` (films through ffmpeg; the hand-over note names `probe.rs`),
the picture loader in `crates/lumap-sources/src/` (grep `image::` there), and what a surface shows while a file cannot be shown, and how it comes back, in
`crates/lumap-sources/src/mend.rs` (its rule: the wall never shows an error). The work
the note above describes is on a branch on the owner's computer, never compiled; start from
it if it can be reached, else from this list.

UI/UX. A person notices this as "my photo looks right now", and as words where there were
none:
- A file lumap cannot open says what it is and what to do, on its tile in the Library and in
  the status line: "This is a HEIC photo. lumap cannot open those yet: save it as JPEG on
  your phone and add it again." (and the same for WebP, if it stays unsupported).
- A half-copied photo: "This photo is not all there yet. lumap will try again when the copy
  has finished." and it does.
- A film whose file went away: its tile says "File not found" with "Find it..." and it comes
  back by itself when the file does.
- Nothing new to press for colours: they are simply right. For the expert, the tile's hover
  names what was read ("Display P3", "HDR, mapped down").
- During a show a missing or broken file never puts a message on the projector: the surface
  stays black and the words are on the laptop.
- Words are text, not a colour alone; the tile's trouble mark has a spoken name.
- Words to update: `docs/design/media.md`, `docs/reference/troubleshooting.md` for each new
  message, `cargo xtask docs`, `CHANGELOG.md`.

Done looks like: one test per fault with a small made-up file, driven through the way a
person brings media in (the drop and "Add media..." path in
`crates/lumap-session/src/state/dropped.rs`, not a hand-built frame): a P3 photo's red comes
out within a few levels of the right sRGB red; frames 1, 2, 10, 11 play in that order; a VP9
film with a clear corner is clear there; a photo cut short says its sentence and shows when
the file is whole; a film that vanished and came back plays again. Film tests need `ffmpeg`
(`LUMAP_REQUIRE_FFMPEG=1` on CI). Cost: decoding is off the frame loop already; say in the
hand-back that a 1080p film still plays without missed pictures.

Split when taken.
1. Order of frames, the half-copied photo, the vanished film and the words for WebP and HEIC.
2. Colours of photos (P3) and untagged films.
3. HDR films and VP9 transparency.
4. The grey rectangle round dark photos, if it is not already another to-do (check the list
   first).

## Docs & ADRs to update

docs/design/media.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/media-colours at 578a50a2 in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example media_look; test media in the lead scratchpad folder m), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. probe.rs conflicts on merge: keep both sides.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
