---
id: media-opens-in-its-true-colours
title: Photos open in their true colours, and a half-copied one says so
status: open
priority: 1
area: sources
files: [crates/lumap-sources/src/sequence.rs, crates/lumap-session/src/state/dropped.rs]
depends: []
added: 2026-12-21
---
The films' part and the order of a frame folder are written (docs/plans/untested/media-opens-in-its-true-colours.md):
HD films with no colour tags, HDR films, see-through VP8 and VP9 films, and 2 before 10. What is
left, one fault at a time:

1. iPhone photos (Display P3) are shown in the wrong colours: read the picture's own colour
   description (its ICC profile) and turn it to sRGB. `load_photo` and `decode` in
   `crates/lumap-sources/src/sequence.rs` do not look at it.
2. A half-copied photo may show grey and say nothing (not tried again on 2026-12-22): "This photo
   is not all there yet. lumap will try again when the copy has finished." `mend.rs` already
   looks at the file again by itself, once the photo is refused.
3. A dark photo shows the projector's grey rectangle round it. Check the list first: it may be
   another to-do.
4. HEIC, WebP and the like are refused with "is a kind of picture lumap cannot show. Save it as
   JPEG or PNG and drop that." (`crates/lumap-session/src/state/dropped.rs`). Wanted: the kind by
   name and how to save it on the phone ("This is a HEIC photo. ...").
5. A film in a wide colour space that is not HDR (BT.2020 or Display P3 primaries without PQ or
   HLG) has its numbers read right but its primaries not turned, so it is a little pale. Rare.

Already there, read from the code and not run: a film or photo whose file went away says so,
offers "Relink file..." and comes back by itself (`mend.rs`).

UI/UX. A person notices this as "my photo looks right now", and as words where there were none.
Nothing new to press for colours. During a show a missing or broken file never puts a message on
the projector: the words are on the laptop. For the expert, the tile's hover names what was read
("Display P3"). Words are text, not a colour alone. `FrameSource::picture_note` carries such a
sentence to the content's settings already.

Done looks like: one test per fault with a small made-up file, driven through the way a person
brings media in (`crates/lumap-session/src/state/dropped.rs`): a P3 photo's red comes out within a
few levels of the right sRGB red; a photo cut short says its sentence and shows when the file is
whole.

## Docs & ADRs to update

docs/design/media.md, docs/reference/troubleshooting.md for each new message.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/media-colours at 578a50a2 in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example media_look; test media in the lead scratchpad folder m), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. probe.rs conflicts on merge: keep both sides.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.

Note (2026-12-22, films-writer): Films' part written 2026-12-22 from nothing, not built or run: see docs/plans/untested/media-opens-in-its-true-colours.md. The branch on the owner's PC (D13, above) was out of reach; when it is pushed, compare its film part with this one and keep one.
