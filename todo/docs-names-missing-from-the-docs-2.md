---
id: docs-names-missing-from-the-docs-2
title: 112 names on the screen that no docs page mentions: Ambient, Interactive and Perform
status: open
priority: 2
area: docs
files: [docs/ambient/room-lamp.md, docs/ambient/automations.md, docs/ambient/pieces.md, docs/ambient/day-parts.md, docs/ambient/notifications.md, docs/interactive/companion.md, docs/interactive/co-pilot.md, docs/interactive/game-mode.md, docs/perform/cues.md, docs/perform/music.md, docs/perform/setlists.md, docs/perform/recording.md, docs/perform/show-maker.md]
depends: []
added: 2026-12-15
---
From the keyword audit of 2026-12-15 (every string on the app's screens looked up on every page of
`docs/nav.json`, What's new and the landing page).

What is wrong: these names are in the app and on no page. A person who meets one finds nothing in
the search: a hole in the docs, not only in the links.

What to do: on the page named, say what the thing does and when you would want it, in the step or
table where it belongs. Read the code or the tooltip first; write the name as the screen does, so
`cargo xtask check-docs` holds it. Names that belong together (the choices of one list) share one
line or a table. If docs-rewrite-* is being done on that page, do it there and delete the line here.
A name that turns out to be nowhere a person can see goes into the ordinary names of
docs-links-4-check-every-name-has-a-state with that reason.

- docs/ambient/room-lamp.md: Fixed shade; Solar Sun; Amber shade; Cool mist; Hold my shade; Glow
  through shows; Lamp glow; Flash on tile alerts; React to game events; Priority; Active owner;
  Granular motor, speed & lightbar lab; Locate the lamp; Hold this shade (Follow Show, holding
  it); Follow time of day; Max 100%; In the beam; Locate in beam; Approaching controller; Entering
  controller; Inside controller; Launching to room; Turn the controller on; Controller OK
- docs/ambient/automations.md: Controller shaken; Wall toast; Webhook & OSC notifications; Start
  remote webhook; Starter recipes; Test topic; Test message; Send ambient away; Ambient turns on;
  Ambient turns off; Any camera zone; Any hand gesture; Presence changes; Custom rule; Custom
  address
- docs/ambient/pieces.md: Adapt to room light; Check legibility; Clear ambient; Add layer; Piece
  fills its surface; Near to far; Play this piece's sound once; Hear the ambient sounds; Draw it
  under the piece below it
- docs/ambient/day-parts.md: Preview an hour; Guess from timezone
- docs/ambient/notifications.md: Light sweep; No entrance; Rich (chip, plate, entrance); Plain
  (one line); Split complementary; Auto (from the picture)
- docs/interactive/companion.md: Enable AI Companion; Auto projector; Stay beside user (camera);
  Follow user (camera); Expressive face; Glowing orb; Minimal card; Retro terminal; Adaptive text
  size on soft walls; Idle sleep (s); Auto-avoid blurry zones; Auto-avoid shadows; Auto-avoid
  cluttered areas; Pause during running shows; Enable AI vision feed; Let external AI override
  view filters; Simulate focus blur; Mask user dead zones; Sprite sheet image; Head layer; Best AI
  spot; Developer plug-in (lumap.companion.v1)
- docs/interactive/co-pilot.md: Assistant budget; Enable assistant; Show notes; Pause Lab
  automation; Resume Lab automation
- docs/interactive/game-mode.md: Room speakers; Controller (USB only); Tilt the controller to
  steer; Game sounds; Fallback to Ambient when game closes; All surfaces (stage)
- docs/perform/cues.md: Cut (0 s); Quick fade; Edit cue lamp colour; Overwrite this cue with the
  live look; Update with the live look
- docs/perform/music.md: Halve its tempo; Double its tempo; Open this controller now
- docs/perform/setlists.md: Return to ambient at the end; Gap (s); Countdown (s); Record it when
  it plays; + Current show
- docs/perform/recording.md: Other cameras that film each take:; Cameras are chosen before a
  recording starts
- docs/perform/show-maker.md: First light; Deep water; Laser lines; Plasma storm; Wildfire;
  Everything at once; Snowfall; Contour map

Their lines in docs/ordinary-names.txt (under "on no page yet") move to the first heading, or go when
the name becomes a term.

Done when: each name above is found by the docs search on its page, and `cargo xtask check-docs` and
`check-site-docs` pass.
