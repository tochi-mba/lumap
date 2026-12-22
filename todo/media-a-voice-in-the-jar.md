---
id: media-a-voice-in-the-jar
title: Project Media: A voice in the jar, cover the thing that glows and hear who left a message
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/audio/mixer.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life, media-flick-it-at-the-wall]
added: 2026-12-15
---

Pitch: Say something into the phone, pick a real thing in the room, and it glows until someone
covers it with a hand and hears you.

The moment: A guest puts a hand over the mug on the shelf and a friend who could not come wishes
them happy birthday.

How it works: Record up to 30 seconds on the phone's secure page or the laptop's microphone, then
click an object in the wall photo. Its outline breathes with light. When that object is covered,
and the space round it is not, the sound plays and a ribbon of light rises from it, as wide as the
voice is loud. The second thing you notice: the glow is dimmer after each listening, and after the
last one a spark flies off and the jar is empty. No camera: a controller button or a click opens
it. No scan: you draw an oval. Music dips while it speaks. No people: it glows. Kept: the sound
file, with the show, until it is empty or removed. It is never turned into text: the browser's
speech recognition can send sound to the browser's maker, so it is not used.

Settings: Can be heard 1 time, 3 times, always (3); Opens: by hand, when someone comes in, on a
date (by hand); Loudness 0 to 100 % (70); Glow colour (amber).

Built from: `wand::pick`, `Seen::shadows`, `MixedAudioOut` in
`crates/lumap-sources/src/audio/mixer.rs`, the secure page in `crates/lumap-control/src/web/tls/`.

Hard part: Someone walking past covers the mug too. Ask for the object dark and most of the ring
round it still lit, for half a second.

Done when: a test plays a hand over the object (opens) and a body crossing (does not); a heard-out
jar's file is gone from the disk.

Size: medium. Wow: 5.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. `MixedAudioOut` is in `crates/lumap-sources/src/audio/mixer.rs` (995 lines: new code goes in a new file), `pick` in `crates/lumap-vision/src/wand.rs`, the secure page in `crates/lumap-control/src/web/tls/`. `Seen::shadows` is not found by grep for `struct Seen` in `crates/lumap-vision`; find what the room effects read shadows from before starting.

On a real bedroom wall. A mug on a shelf whose outline breathes with amber light, about once every four seconds. When a hand covers it a ribbon of light rises from it, as wide as the voice is loud. After the last listening one spark flies off and the glow is gone.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "A voice in the jar"; its picture: a mug on a shelf with a glowing outline and a ribbon of light rising.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then "Record" (up to 30 seconds, with a level meter and a count-down), then a click on the thing in the wall photo. "Listen" plays it back before it is kept, "Record again" replaces it.
- Under the tile, one line on what is kept: "Keeps: your recording, with the show, until it has been heard out or you remove it."
- When it cannot work it says why and what to do next: no microphone ("lumap found no microphone. Record on your phone instead." with the code for the secure page); no scan ("Draw an oval round the thing" on the wall photo); no camera ("Nobody can open it by hand without a camera. Open it with a controller button or a click." and the "Opens" setting shows only those); a recording with no sound in it ("That was silent. Try again nearer the microphone.").
- Undo: adding it is one undo step. Removing a jar deletes its sound file, so it asks first ("Remove this message? It cannot be brought back.").
- During a show: a jar opens by a hand, a controller button or a cue, never by a click on the projector. The music dips while it speaks and comes back after. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone. The glow dimming after each listening is also told in the inspector in words ("Heard 2 of 3 times").
- Phone remote: recording on the phone is part of this to-do: the secure page gets one "Record a message" button for the Full and Room roles only, never for a guest link.
- Words to update: `docs/design/library.md` and `docs/interactive/phone-remote.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: the breathing is slow, the ribbon is a narrow band, and the object is lit, not the place where a face would be when someone leans over it (keep the ribbon above the object, dim).
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, records with the fake microphone and clicks a thing in the wall photo, finds the source in the show, and Undo takes it out; the two tests under "Done when" (a hand opens it, a body crossing does not; a heard-out jar's file is gone from the disk), and a test that a guest link cannot record. What needs
the rig is a card in `tryout/`, never a claim.

Split when taken.
1. The jar with a recording from this computer's microphone, opened by a click or a controller button.
2. Opening by a hand over the thing (the camera), with the walking-past test.
3. Recording from the phone's secure page.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-media-a-voice-in-the-jar.md -- document permission/privacy tier boundaries, external helper / secret handling, and local-only/SSRF invariants.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
