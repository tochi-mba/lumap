---
id: media-flick-it-at-the-wall
title: Project Media: Flick it at the wall, swipe a photo off your phone and it lands on the shelf
status: open
priority: 1
area: library
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---
Build this early: the drawing, the voice and the photo line use the same safe way in from a phone.

Pitch: Swipe a photo up off your phone and it flies to the wall, bumps down onto the real shelf
and leans there.

The moment: The photo leaves the phone under your thumb and lands in the room.

How it works: The remote page takes or picks a photo and waits for a flick. Its speed and angle go
with it. On the wall the photo arrives large, shrinks as it flies away from you, hits, tumbles
over real ledges and comes to rest upright. The second thing you notice: on a crowded shelf it
pushes the others along, and the last one falls off the end. No scan: it lands at the bottom of
the surface. No music or other people needed. Kept: the photo, with the show, until its time is up
or you press *Keep*. The phone makes the photo smaller first, which also drops the place it was
taken.

Settings: Who may throw: me, or guests with my OK (me); Stays 1 minute to all night (30 minutes);
Size 10 to 50 % of the wall's height (20).

Built from: `crates/lumap-control/src/web/mod.rs` and `routes.rs` (a request is read as text and
cut at 64 KB today, so pictures need a route of their own), `roles.rs`,
`crates/lumap-vision/src/physics/`.

Hard part: Accepting files from a phone safely. Take JPEG only, at most 4 MB, decode it before
keeping it, give it a name of lumap's own, and show a guest's photo to the host first.

Done when: tests refuse a file that is not a picture, one that is too big and one from a link that
may not send; a real phone's photo lands upright.

Size: medium. Wow: 4. Build this early: ideas 6, 9, 11 and 17 use the same door.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built, but its hard part is: The way in from a phone exists already: `POST /api/photo/upload` in `crates/lumap-control/src/web/photo_upload.rs` (JPEG, PNG and WebP by their first bytes, 16 MiB at most, the roles Full and Room, plain link or secure), and `drain_photos` in `crates/lumap-control/src/web/mod.rs` hands the photos over; grep finds no caller of `drain_photos` in `crates/lumap-app` yet. The to-do's line that a request is cut at 64 KB still holds for the other routes (`crates/lumap-control/src/web/mod.rs`, the check on `body_length`), so use the photo door; do not build a second one. Its limits differ from the ones written above (JPEG only, 4 MB): keep the door's own unless there is a reason, and say which in the guide. The physics is in `crates/lumap-vision/src/physics/`.

On a real bedroom wall. The photo arrives large, shrinks as it flies away, hits the wall, tumbles over the real shelf edge and comes to rest leaning upright, about 40 cm tall (20 % of the wall's height), with its light outside the print cut to black.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "Flick it at the wall"; its picture: a phone with a photo leaving its top edge towards a shelf.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then the code for the phone. The remote page then shows "Choose a photo" and, with one chosen, "Swipe up to throw it".
- Under the tile, one line on what is kept: "Keeps: each photo, with the show, for 30 minutes unless you press Keep."
- When it cannot work it says why and what to do next: a file that is not a picture or is too big ("That is not a photo lumap can show" / "That photo is too big"), each said on the phone, where the person is; the phone not on the home network (the page says "Join the same Wi-Fi as lumap"); a guest's photo waits and the laptop says "A guest sent a photo. Show it?" with "Show" and "No", and the guest's phone says "Waiting for the host".
- Undo: adding it is one undo step. "Keep" and "Take it down" are on each landed photo in the Library; taking down the last one asks nothing, since the person's own copy is on their phone.
- During a show: photos from the owner's phone land as usual. A guest's photo still needs the host's OK, asked on the laptop and the owner's phone, never on the wall. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone. The swipe has a button beside it ("Throw it") for anyone who cannot swipe.
- Phone remote: this is a phone feature: a "Throw a photo" button on the remote page for the Full and Room roles; guests only when "Who may throw" is set to "Guests, with my OK" (`crates/lumap-control/src/web/roles.rs`). The page is `crates/lumap-control/assets/remote.html` with `remote.js`, tested by `tests/remote/`.
- Words to update: `docs/design/library.md` and `docs/interactive/phone-remote.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: hold a photo's white under full (the to-do for photos on a line says 70 %), and land photos on ledges and walls, not where the camera sees a person standing.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, (the test) posts a JPEG to the door as the phone would, finds the source in the show, and Undo takes it out; the three refusals under "Done when" (not a picture, too big, a link that may not send) as HTTP tests on the real route, a test in `tests/remote/` that the page shows the button for the right roles only, and a guest photo that does not land until the host says so. What needs
the rig is a card in `tryout/`, never a claim.

Split when taken.
1. A photo sent from the owner's phone lands on the bottom of a surface (no flick, no physics).
2. The flick's speed and angle, the flight and the tumble over real ledges.
3. Guests with the host's OK, and "Stays" with "Keep".

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-flick-it-at-the-wall.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: raised to priority 1 (audit section 3, priority inversion): a to-do of that priority has this one in its depends.
