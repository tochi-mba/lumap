---
id: media-bring-it-to-life
title: Bring it to life: the part of the Library that turns your own pictures into something in the room
status: open
priority: 1
area: library
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/library_menu.rs, crates/lumap-core/src/project/source_def.rs, crates/lumap-session/src/room.rs]
depends: []
added: 2026-12-15
---
Groundwork for the Project Media ideas. A new header, Bring it to life, in the media part of the
Library with one tile per idea: click the tile, pick the picture, two clicks. The same names go in
a media tile's right-click menu.

What runs them: one new source kind beside Room: a projector, the content it uses, and which
treatment. It runs on the same kind of thread as RoomSource and reads the same scan, shadows,
beats and motion, but draws at half the projector's size or better, because a third is too soft
for photos.

Cutting out: a new cutout.rs in crates/lumap-vision/src, built on features/contours.rs.
Transparent PNGs are used as they are, plain backgrounds are removed, a busy photo gets a rounded
card edge.

Privacy, the same for every one: nothing is sent anywhere. Everything kept is in <show>.media/
beside the show file, and Delete everything I brought empties it. Nothing is shown or kept until
the person chooses it, and each tile says in one line what it keeps and for how long. Nobody is
ever recognised: no face matching, no hand matching.

Done when: one treatment goes end to end (Something is behind the wardrobe is the smallest), a
test empties the folder, and a show moved to another folder still finds its pictures.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done; read from the code, not run)

As the code stands. Nothing of this is built: grep for "Bring it to life", "Delete everything I
brought" and `cutout` in `crates/` finds nothing. What it stands on is there:
- the Library's filter pills, among them "Project Media" (`filters` in
  `crates/lumap-app/src/editor/panels/steps/content_features.rs`), and the media part itself in
  `crates/lumap-app/src/editor/panels/steps/content_drop.rs` ("In this show", "Add media...",
  "Live input", and the empty line "Nothing of yours here yet. Drag a photo or a film from a
  folder onto a surface, or press Add media.");
- `Tile` and `Filter` in `crates/lumap-app/src/editor/panels/steps/content.rs`, and the
  right-click menu in `library_menu.rs` beside it;
- `SourceKind::Room` in `crates/lumap-core/src/project/source_def.rs` and its runner
  `RoomSource` in `crates/lumap-session/src/room.rs`, which the new kind sits beside.

UI/UX.
- Where: Design workspace, Library tab, filter "Project Media". A new header "Bring it to
  life (N)" under "In this show", one tile per treatment, each with a picture of what it does
  and a name that says it. It is also shown under the filter "All", so a person who never
  presses a filter still meets it.
- Two clicks: the tile, then the picture. The picture is chosen from what is in the show
  already, or with "Add media..." from a folder. With a media tile selected first, the tile
  uses that picture and it is one click. The same names are in a media tile's right-click
  menu under "Bring it to life".
- Each tile says in one line what it keeps and for how long, in plain words ("Keeps: your
  picture, with the show, until you remove it").
- Empty and failed states, each with a next step: no picture in the show yet ("Add a photo
  first" with the "Add media..." button beside it); no scan for a treatment that needs one
  ("This needs a scan of the room" with the button that starts one); a picture that will not
  open ("lumap could not open that picture. Try a JPEG or a PNG.").
- "Delete everything I brought" is in the same part of the Library. It is destructive, so it
  asks first, says how many files go and that the pictures in the person's own folders are
  not touched, and is a danger button (`danger_button` in `crates/lumap-app/src/theme.rs`).
  It is refused during a show, with the reason on hover.
- Adding a treatment is one undo step. Undo of the delete cannot bring files back, and the
  question says so.
- During a show: no treatment starts by itself, nothing here puts editor UI on the projector,
  and blackout covers every treatment like any content.
- Every tile is a button named by the treatment, reached with Tab; a tile that cannot be used
  says why in words, not by greying alone.
- Phone remote: nothing in this change. `media-flick-it-at-the-wall` is the first that uses
  the phone.
- Words to update: `docs/design/library.md` and `docs/design/media.md`, the new names in
  `docs/terms.json`, `cargo xtask docs`, one line in `CHANGELOG.md`.

Cost. The treatments draw on their own thread at half the projector's size or better, so a
frame of the show still takes 8 ms or less. Say the draw time of the first treatment at
1920x1080 in the hand-back (a release test that prints it), and check on the rig that the
count of missed pictures (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides "Done when" above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/library_menu_tests.rs`) clicks the tile and a picture
and finds the source in the show, and Undo takes it out; a test presses "Delete everything I
brought", answers the question, and finds `<show>.media/` empty and the person's own files
still there; the project format gains a kind, so add the migration test with a literal old
file if `SCHEMA_VERSION` moves.

Split when taken.
1. The new source kind, its runner, `<show>.media/` and "Delete everything I brought", with
   tests and no tile.
2. `cutout.rs` in `crates/lumap-vision/src` with its tests on photos.
3. The header, the tiles and the right-click menu, with `media-something-behind-the-wardrobe`
   as the one treatment that goes end to end.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-bring-it-to-life.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: raised to priority 1 (audit section 3, priority inversion): a to-do of that priority has this one in its depends.
