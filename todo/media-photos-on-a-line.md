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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
