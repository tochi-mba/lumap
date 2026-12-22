---
id: media-photos-on-a-line
title: Project Media: Photos on a line, they hang from the real shelf, sway, and can develop at midnight
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fields/anchors.rs, crates/lumap-vision/src/room_fx/nature.rs, crates/lumap-sources/src/widget/files.rs, crates/lumap-control/src/web/roles.rs, crates/lumap-control/assets/remote.html, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Three ideas, one line, built in this order: your own photos on threads from a real shelf (and the
small rope solver that other pieces reuse); photos from a folder as they arrive; guests' photos
from the phone remote, held by the host and developed together at midnight.

Pitch: Your photos hang on threads from the real shelf, and sway when someone walks past.

The moment: You cross the room and the photos stir behind you, one after another.

How it works: Small prints with white edges hang from the ledges the scan found. Each is a
pendulum: long threads swing slowly, and neighbours tug each other. A passing shadow pushes them
and the bass nudges them. Every few minutes one unpegs, see-saws down like paper and settles on
the ledge below, and a new one takes its place. The second thing you notice: a hard swing turns a
print over, and the date is pencilled on its back. No scan: they hang from a line across the
surface. No people or music: a draught every half minute. Kept: only where the photos are on the
disk.

Settings: Photos (a folder or a choice); How many 3 to 12 (6); Swing 0 to 100 % (40); New photo
every 1 to 30 minutes (5).

Built from: `Rail` in `crates/lumap-vision/src/room_fields/anchors.rs`, `Drive` in
`crates/lumap-vision/src/room_fx/nature.rs`, the photo loader in
`crates/lumap-sources/src/widget/files.rs`.

Hard part: White edges glare. Hold them at 70 % and cut the light outside each print to black.
Small prints need half-size drawing to stay sharp.

Done when: a render shows every thread starting within 2 px of the ledge line; a test shows a
pushed print come to rest within ten swings.

Size: medium. Wow: 4.

Also asked for as "The darkroom at midnight" (project media), to fold in:

Pitch: Guests take photos all evening that nobody can see; at midnight the room goes red and the
photos develop on a line across the wall.

The moment: Blank sheets on a line, red light, nobody talking, and then a face comes up out of the
white.

How it works: A guest scans a code and gets a camera page: a shutter, a counter and no pictures
back. The page says who will see the photos and offers *Take it back* for each one. At the chosen
hour the host sees them on the laptop only and unticks any. Then the room dims to red, sheets hang
from the shelf as in idea 10, and each photo comes up darks first, like real paper. The second
thing you notice: now and then the whole wall trembles like the liquid in a tray. Music: each
photo settles on a bar. No scan: a line across one surface. No guests: it develops a folder you
choose. Kept: the photos, with the show, until noon the next day unless the host keeps them.

Hard part: People's consent, and one guest sending something nasty. Nothing reaches the wall
without the host's tick, each link has a shot limit, and a photo taken back goes even after the
tick.

Also asked for as "The drying line" (widgets), to fold in:

Pitch: A line hangs between two real corners of the room, and every photo taken tonight is pegged
on it, dark and dripping, and develops while you watch.

The moment: Someone takes a picture, and twenty seconds later it comes up out of the black on the
wall, swinging.

How it works: The line sags between two corners the scan found, or two pins. Up to five prints
hang from it, each about 300 pixels wide with a pale border, swinging on its peg. A new one
arrives nearly black and develops from the shadows up in twenty seconds. When there is no room,
the oldest unpegs, flutters down and lies against the shelf before it fades. Second thing: the
prints all swing a little when someone walks past (live camera on), or with the music. No scan:
from corner to corner of the surface.

What a guest sees: A darkroom, with themselves in it.

Where the information comes from: A folder on this computer (the *Photo frame*'s), so anything
that puts photos there works, and a new *Hang a photo* button on the phone remote over the home
network.

Private: These are photos of people, so *Ask me first* is on: each print sent from a phone waits
for the host. Photos never leave the computer. The place and time stored inside a photo sent this
way are removed when it is saved. Never on the wall: those, the file's name, or who sent it.

Missing or stale: An empty folder is a line with bare pegs. A photo that will not open is skipped.
When nothing new comes, older ones take turns.

Hard part: The remote takes no files today. The route needs a size limit (8 MB), PNG and JPEG
only, checked by decoding the picture and saving it afresh, and a guest link that can do this and
nothing else. Ship it first with the folder alone.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. `Rail` is in `crates/lumap-vision/src/room_fields/anchors.rs`, `Drive` in `crates/lumap-vision/src/room_fx/nature.rs`, the photo loader in `crates/lumap-sources/src/widget/files.rs`. The line "The remote takes no files today" is out of date: The way in from a phone exists already: `POST /api/photo/upload` in `crates/lumap-control/src/web/photo_upload.rs` (JPEG, PNG and WebP by their first bytes, 16 MiB at most, the roles Full and Room, plain link or secure), and `drain_photos` in `crates/lumap-control/src/web/mod.rs` hands the photos over; grep finds no caller of `drain_photos` in `crates/lumap-app` yet. Its limits differ from the ones written above (8 MB, PNG and JPEG): keep the door's own unless there is a reason.

On a real bedroom wall. Six small prints with pale edges hang on threads from the real shelf, each about 20 cm wide, lit at 70 % with black outside each print. They sway a little when someone walks past. In the darkroom version the wall is a dim red and each photo comes up from nearly black over twenty seconds.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "Photos on a line"; its picture: small prints hanging on threads from a shelf.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then the photos ("Choose photos" or a folder).
- Under the tile, one line on what is kept: "Keeps: only where your photos are on the disk. Guests' photos: with the show, until noon the next day unless you keep them."
- When it cannot work it says why and what to do next: an empty folder (a line with bare pegs, and "Put photos in this folder" with a button that opens it); a photo that will not open is skipped and named in the Library, not on the wall; no scan ("They will hang from a line across the surface. Scan the room to hang them from the shelf.").
- Undo: adding it is one undo step. Removing the line is one undo step. Deleting guests' photos asks first.
- During a show: the photos sway and change by themselves. A guest's photo never reaches the wall without the host's tick, asked on the laptop and the owner's phone only. The red darkroom light is a cue or a button, never automatic in a show. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone. The host's list of waiting photos is a list of tick boxes with the time each was sent as its name, not pictures alone.
- Phone remote: the third part: a guest link that can take a photo and do nothing else (a new role beside Guest in `crates/lumap-control/src/web/roles.rs`), which says who will see the photos and has "Take it back" for each. The page is `crates/lumap-control/assets/remote.html`, tested by `tests/remote/`.
- Words to update: `docs/design/library.md`, `docs/design/widgets.md` and `docs/interactive/phone-remote.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: white edges are held at 70 % and the light outside each print is black, as the to-do says. The tray tremble in the darkroom is slow. Prints hang on the wall, above where people sit.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, picks a folder of test photos, finds the source in the show, and Undo takes it out; the two under "Done when" (every thread starts within 2 px of the ledge line; a pushed print comes to rest within ten swings); for the guests' part, HTTP tests that the photo-only link can do nothing else and that a photo taken back is gone even after the tick. What needs
the rig is a card in `tryout/`, never a claim.

Split when taken.
The to-do names three parts, in this order; each is a change:
1. Your own photos on threads from a real shelf, and the small rope solver.
2. Photos from a folder as they arrive ("The drying line": they develop over twenty seconds).
3. Guests' photos from the phone, held for the host and developed together at a chosen hour ("The darkroom at midnight"). This one changes what a phone may do, so it gets a reviewer who did not write it.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-media-photos-on-a-line.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
