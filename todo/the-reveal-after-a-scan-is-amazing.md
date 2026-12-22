---
id: the-reveal-after-a-scan-is-amazing
title: The reveal after a scan is the best thing lumap does, and the lamps are part of it
status: open
priority: 1
area: scan
files: [crates/lumap-app/src/editor/scan/reveal.rs]
depends: []
added: 2026-12-21
---
Asked for by the owner on 2026-12-21: after a scan, Show it on the wall is really plain and not futuristic enough; it is the first effect people ever see on their own room and must be an amazing first impression. The controller lamps must light up in time with it by where they really are in the room.

Today (crates/lumap-session/src/scan/reveal.rs, crates/lumap-app/src/editor/scan/reveal.rs, live_gamepad.rs 74-160): 3.6 s, one vertical line in one flat yellow crosses left to right, edges glow behind it, outlines draw themselves, fade. It is painted with egui strokes and has no glow, depth or colour. A lamp follows only how far left or right it is; height and distance are ignored, and it always shows the same yellow.

The design, about 9 seconds, all of it made from this scan (edges, depth or its order, found surfaces, corners, ledges) and drawn with the room effects' glow kit:
1. Dark (0 to 0.6 s). The room goes to true black. One point of light wakes at the centre of the reach, or AT a located controller when there is one: the scan starts from the thing in your hand.
2. Pulse (0.6 to 3.6 s). A sonar shell spreads from it through the room in 3D where depth is known: it reaches near things first, bends round boxes and spills into corners. Its front is white-hot, a few pixels wide, with a cyan body and a violet afterglow, over a fine point-cloud shimmer lying on the real surfaces; each real edge ignites as the front crosses it and rings on.
3. Lock (3.6 to 6 s). Every found surface locks on in turn, by distance from the pulse: corner brackets fly in from outside and snap to its real corners, one bright run goes round its outline, a hologram grid lies on its face in its own perspective, then a small label types its name if it has one. One soft tick each when sound is on. With no found surfaces the longest edges and corners take the part.
4. Finish (6 to 8 s). All of it breathes in, then a flash runs back through every edge of the room at once with a colour sweep, and the locked faces fill with slow aurora light.
5. Hand over (8 to 9 s). It melts into the show, or into the ambient scene, never to black.

Lamps, by where they really are: distance is measured along the pulse from its start to each lamp's own place, height as well as left and right, and depth where known. A lamp is dark until the front reaches it, then flares white-hot with one rumble tap, settles into the colour of the wave where it stands, sends its own ring back into the picture, flickers as objects near it lock, and goes off with the finish at the same instant as the wall. Several lamps fire in the order the wave meets them. A lamp the camera saw outside the picture fires when the wave would have got there. A lamp nobody has located joins only the finish. Take the lamp's Bluetooth delay into account so it does not lag the wall (the sends are throttled to 20 a second: send the flare at once).

It stays an honest check: brackets and edges sit exactly on what the scan found. Nothing within the border of the projector's reach. Under the photosafe limit of 3 whole-picture flashes a second, and calm with reduced motion. Skipped by any key, click or Go live. Several projectors share one clock and one wave. The scan sheet's preview shows the same moments. Plays again from Show it on the wall. Under 12 ms a frame at 1920x1080.

Done when: rendered to sheets in the test room (flat wall, room with depth, no found surfaces, three lamps) and looked at against the bar of a clip somebody would post; tests cover the order lamps and surfaces fire in, the flash limit, skipping, the border and what plays with an empty scan. Uses the kit from the room effects work (todo/fx-kit) and the reach (beam-border-is-not-a-room-edge).

Where it lives, checked 2026-12-22: the timing and order are in
crates/lumap-session/src/scan/reveal.rs; the drawing is
crates/lumap-app/src/editor/scan/reveal.rs; the lamps follow it in
crates/lumap-app/src/editor/live_gamepad.rs (`sweep_lights`); *Show it on the wall* is a button
in crates/lumap-app/src/editor/panels/scan/studio.rs; the reduce-motion setting is
`settings.reduce_motion` (crates/lumap-app/src/editor/panels/settings.rs); the glow kit is
crates/lumap-vision/src/room_fx/fx_kit.rs and light_kit.rs; a tool on the wall already comes off
for the reveal (crates/lumap-app/src/editor/ui_tests/tool_tests.rs). `beam-border-is-not-a-room-edge`
and `fx-kit` are no longer on the list.

UI/UX, added to the design above:
- It plays by itself when a scan ends and again from *Show it on the wall*. While it plays the
  editor shows one line, "Showing your room on the wall. Press any key to skip." Any key, a
  click, *Go live* and blackout end it at once; blackout wins over everything.
- With reduce motion on: no pulse and no flash; the outlines and brackets fade in over two
  seconds and hold. The lamps come up once, softly, with no rumble.
- With sound off there are no ticks; with no controllers nothing is said about lamps.
- With no projector window open: the reveal plays in the editor's preview only and the sheet
  says "Open the projector's window to see it on the wall" with the button.
- Safety: the finish flash is one flash, not a train; never a full white picture (the white-hot
  front is a thin line); the first second is dark, so nothing bright meets eyes adjusted to the
  scan. The beam dimming for people in the light still applies.
- It is content of the scan, not editor UI: nothing but the reveal's own drawing reaches the
  projector, and the label it types is the surface's own name.
- The skip line and the button have accessible names; nothing depends on colour.
- Guide: docs/rig/scan.md; CHANGELOG under Changed.

One thing to settle: the design says "under 12 ms a frame at 1920x1080" and the list's target
for content is 8 ms. Measure it with the sheet example the note names and write the number in
the change; if it is over 8 ms, say why that is accepted for nine seconds.

Size: the work is written on the branch in the note. If it has to be redone from here, split:
(1) the pulse, lock and finish on the wall with the tests; (2) the lamps by their real place;
(3) several projectors on one clock and the scan sheet's preview.

## Docs & ADRs to update

docs/rig/scan.md (what plays after a scan), docs/design/room-effects.md if the kit grows, docs/images if a picture shows it.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/scan-reveal at e9c93111 in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example reveal_sheets, features test-sandbox, run with --quick), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Round 2; needs cargo fmt. Lamps must light by their real position during the reveal.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
