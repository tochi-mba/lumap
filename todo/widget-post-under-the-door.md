---
id: widget-post-under-the-door
title: New widget: Post under the door, a notification arrives as feet and an envelope
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/live_input/notices.rs, crates/lumap-sources/src/banner/accent.rs, crates/lumap-core/src/rules/mod.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [room-effects-read-live-information]
added: 2026-12-15
---

Pitch: Light shows under a real door; when a notification comes, the shadow of two feet stops
behind it, an envelope slides through, and it stands on the shelf, sealed, until you ask.

The moment: Two feet, a pause, the envelope. People look at the door handle.

How it works: A soft strip of light sits along the bottom edge of the door and fades within a
hand's width. For each notification two dark gaps cross the strip, stop, and leave an envelope
that slides out, hops to the nearest ledge and stands there. Its colour is the app's colour. Past
eight they are tied in a bundle with a number on it. Opening one (phone remote, controller button,
or a hand in a camera zone) lifts the flap and shows the words large for twelve seconds. Second
thing: the light under the door is on only while lumap is really listening. No scan: pick the
door's surface by hand. No people needed. Music does nothing.

What a guest sees: Somebody is behind your door, and you have post.

Where the information comes from: Windows' own notification store, through the reader lumap
already has; also `/api/notify`, OSC and the phone remote, so a doorbell can send one. Nothing is
sent anywhere.

Private: This is the private version of the banner. Sealed, an envelope never shows the app's
name, the sender or a word (its colour hints at the app; *Plain envelopes* removes even that).
Never on the wall even when opened: anything that looks like a sign-in code (four to eight digits
beside "code"), and apps on a *Never open* list. Words stay in memory and are never written to a
file or the log.

Missing or stale: If the reader cannot run, the light under the door is out and the inspector says
why. An envelope nobody opened slides back under the door after *Keep for*.

Settings: *The door* (a surface); *Keep for* 1 to 24 hours, default 8; *Plain envelopes*, default
off; *Who may open* (phone, controller, hand), default phone.

Built from: `crates/lumap-sources/src/live_input/notices.rs` (`since`, `FeedState`), `app_colour`
in `crates/lumap-sources/src/banner/accent.rs`, the editor's one notification road (so quiet rules
still hold), `RuleTrigger::CameraZone` in `crates/lumap-core/src/rules/mod.rs`, a new
`room_fx/post.rs`.

Hard part: The foot of the door is often outside the picture or on a shiny floor. Any closed edge
works (a cupboard, a drawer, the side of the door), so let the user pick the edge, and default to
the lowest level edge that is sharp. Clearing an envelope when the notification is dismissed on
the PC depends on Windows removing its row: check that on the rig before promising it.

Done when: Tests show a sealed envelope's frame is the same whatever the words are; a message with
a code never reaches the open letter; nine notifications make a bundle marked 9.

Size: medium. Wow: 5

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This to-do waits for it. UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **Post under the door** (the owner may rename) whose
  moving picture is light under a door, two feet, and an envelope sliding through. It belongs in whichever group `widgets-are-easy-to-find-and-set`
  makes. One click puts it on the selected surface; with none selected the tile says "Pick a
  surface first". Press the tile on a second surface and it is a second one with its own
  settings.
- Settings are in the inspector under the names given above, each with an accessible name
  (`labelled_by` for fields and sliders) and a default that works with nothing typed. Each gets
  a parameter address so OSC, MIDI, cues and undo work.
- It fades in when put on and fades out when taken off. With reduce motion on (Settings) it
  keeps its meaning and drops the lively parts. A live show and Blackout treat it as any
  content; nothing of the editor reaches the projector.
- Instructions and errors are said in the inspector, never drawn on the wall: guests read the
  wall.
- Guide: docs/design/room-widgets.md (and docs/design/widgets.md); its name in docs/terms.json;
  CHANGELOG under Added.
- **The door** is a surface picked by name; the edge it slides under can be picked on the
  canvas ("Pick the edge the post comes under"), defaulting to the lowest level edge.
- Opening an envelope: on the phone remote a button **Open the post** (owner's and room roles,
  never a guest link), a controller button, or a hand in a camera zone, as *Who may open*
  allows. The words stand large for twelve seconds, then the envelope is gone. *Open* on the
  phone shows the words on the phone as well, so the owner can choose not to put them on the
  wall: **Read it here** beside **Show it on the wall**.
- Private by design: sealed envelopes show no app, sender or word. *Plain envelopes* is a tick
  box. The **Never open** list is a plain list of app names in the inspector. Sign-in codes are
  never shown; say so there: "Codes are never shown on the wall."
- The reader is Windows' notification store (crates/lumap-sources/src/live_input/notices.rs).
  Where it cannot run (another system, or Windows said no), the light under the door is out
  and the inspector says why with the next step: "Windows has not allowed lumap to see
  notifications. Open Windows settings." docs/platforms.json gets its row.
- It must follow the quiet rules the notification banner follows (the editor's one notification
  road), so Do not disturb means no feet and no envelope.
- Safety: a soft strip of light a hand wide; the feet are dark gaps; nothing flashes; opened
  words are under full white.

Done looks like, added: a test in tests/remote/ opens an envelope as an owner and is refused as a guest; a UI
test adds an app to *Never open* by keyboard; a test that quiet hours stop the envelope.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Size: medium. Split when taken: (1) envelopes that arrive, bundle and leave, sealed.
(2) opening from the phone, a controller and a hand, with the private rules.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-post-under-the-door.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
