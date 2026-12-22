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

## Docs & ADRs to update

docs/rig/scan.md (what plays after a scan), docs/design/room-effects.md if the kit grows, docs/images if a picture shows it.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/scan-reveal at e9c93111 in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example reveal_sheets, features test-sandbox, run with --quick), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Round 2; needs cargo fmt. Lamps must light by their real position during the reveal.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
