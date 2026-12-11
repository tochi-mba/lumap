---
id: ambient-follows-projector
title: Ambient follows a moved projector: watch, alert, re-fit or redesign
status: open
priority: 1
area: app
files: []
depends: []
added: 2026-12-09
---
While the ambient runs, a cheap check every few minutes compares the camera picture of known projected edges against the reference (or a 2-frame edge flash at a quiet moment) and measures how far the projection slid on the room. Thresholds: under about 2 projector px do nothing; 2-20 px re-fit automatically (a quick partial scan, then every surface follows the named room face it is anchored to, so the clock stays on the door panel); over that, or a face no longer found, stop the ambient pieces that fell off their faces, show an alert on the wall and in the app ('The projector moved: Re-fit, Redesign or Ignore'). Redesign opens a GUI wizard that re-places each piece on the nearest suitable face of the new view (by size, sharpness, flatness), or hands the job to the lab so an AI can redo it. Needs surfaces anchored to faces rather than raw projector pixels. Done: a FakeRig projector nudge of 8 px is followed within 1 px with no alert; a 60 px move alerts and the wizard re-places three pieces.
