---
id: cue-pictures-show-the-look
title: Storyboard: a cue's picture shows the look, not a flat patch of colour
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/steps/storyboard.rs, crates/lumap-app/src/editor/panels/steps/content_previews.rs, crates/lumap-app/src/editor/ui_tests/cue_pictures.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. Perform, Storyboard, 1400 x 860. Each card has a small picture of the room. Northern lights on two walls is two plain mint green shapes; "Opening" and "Warm wash" have the same picture though the second is meant to look different; a test grid is two pale blue shapes. The pictures do not help to find a cue, and the show's own colour patches are louder than anything else in the panel.

Where it lives (read). `paint_room_thumbnail` and `paint_surface_thumb` in `steps/storyboard.rs` fill each surface with one colour from `surface_cue_color`: the source's tint, a fixed blue for a test pattern, a fixed orange for films, pictures and sequences. `look_preview` in `steps/content_previews.rs` already keeps small textures of the looks for the Library.

What is wanted. When a cue is kept, and when it is on, keep a small picture of the projectors as they are drawn (the preview textures are there for the Perform strip: about 96 x 54 a projector is enough) and paint it in the card. Keep it in memory by cue id; do not write it into the show file in this change. Until a cue has one, draw the outlines of its lit surfaces with the look's Library picture inside, dimmed to the cue's opacity, never a flat fill.

UI/UX: the accessible name stays "Room preview for <cue>" and adds what is on, for example "Room preview for Opening: Northern lights on 2 surfaces". A cue that is dark says "dark" in the picture. No new colours.

Cost: nothing is drawn again every frame; a picture is made at most once per keep or GO, and never while the show is live and behind on time.

Done looks like: a UI test keeps two cues with two different looks and reads two different pictures; a test that a show with 40 cues spends no more frame time in the panel than today.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/perform/cues.md` (its picture).
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.
