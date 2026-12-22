---
id: media-the-cover-melts
title: Project Media: The cover melts off its frame and flows back as the next song's
status: open
priority: 3
area: library
files: [crates/lumap-vision/src/room_fx/waterfall.rs, crates/lumap-sources/src/live_input/now_playing.rs, crates/lumap-sources/src/bands.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: The cover of the song that is playing melts off its frame, pours along the real shelf, and
at the next song flows back up as the new cover.

The moment: The song changes and the puddles run uphill.

How it works: Colour leaves the cover from its lower edge, faster in loud passages. Each drop
keeps the colour it left with, pools on real ledges, and drips off their ends. The second thing
you notice: the pool on the shelf is striped with the last three songs, like sand in a bottle. No
music: it melts a picture you choose and puts it back. No scan: it drips down the surface and
fades. No people needed; with *Live camera reaction* on, a hand parts the stream. Kept: nothing;
the cover comes from Windows' own media controls and stays in memory.

Settings: Melts over: the whole song, the last minute, loud passages (the whole song); Thickness 0
to 100 % (50); Songs left in the pool 0 to 3 (3); Picture: the song's cover, or one I choose (the
cover).

Built from: `crates/lumap-vision/src/room_fx/waterfall.rs`, `AlbumArt` in
`crates/lumap-sources/src/live_input/now_playing.rs`, `crates/lumap-sources/src/bands.rs`.

Hard part: The cover is shrunk to 96 px when it is read, which is mush on a wall: read it larger
for this. Mixed colours turn brown, so never mix them, lay them in stripes.

Done when: a test shows every colour in the pool was in the cover; a render shows the new cover
whole four seconds after a song change.

Size: medium. Wow: 4.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. The waterfall is in `crates/lumap-vision/src/room_fx/waterfall.rs`, `AlbumArt` in `crates/lumap-sources/src/live_input/now_playing.rs` (the cover is read small today, as the to-do says), the bands of the music in `crates/lumap-sources/src/bands.rs`. The to-do says the cover comes from Windows' own media controls: on Linux and macOS there is none, so the tile must say so there (`docs/platforms.json`).

On a real bedroom wall. A record cover about 40 cm square on its frame. Colour leaves it from the lower edge in drops that keep their colour, pool along the real shelf below in stripes, and drip off its ends. At the next song the puddles run back up and make the new cover.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "The cover melts"; its picture: a record cover dripping onto a shelf.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then where the cover hangs (a surface).
- Under the tile, one line on what is kept: "Keeps: nothing. The cover comes from this computer's own player and stays in memory."
- When it cannot work it says why and what to do next: nothing is playing or the player gives no cover ("No cover to melt. Play a song, or choose a picture."); not on Windows ("lumap cannot read the cover on this computer. Choose a picture instead."); no scan ("It will drip down the surface and fade. Scan the room to let it pool on the shelf.").
- Undo: adding it is one undo step. Removing it is one undo step.
- During a show: it follows the song by itself; a song change never interrupts a cue. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone.
- Phone remote: nothing new.
- Words to update: `docs/design/library.md` and `docs/design/status-and-now-playing.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: drops and pools move slowly; loud passages speed the melt, they do not flash it. Colours are never mixed to white.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, picks a surface with a fake cover from a fake player, finds the source in the show, and Undo takes it out; the two under "Done when" (every colour in the pool was in the cover; the new cover is whole four seconds after a song change). What needs
the rig is a card in `tryout/`, never a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-the-cover-melts.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
