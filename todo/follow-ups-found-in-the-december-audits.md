---
id: follow-ups-found-in-the-december-audits
title: Follow-ups the December audits found and nobody wrote down yet
status: open
priority: 2
area: app
files: [CHANGELOG.md]
depends: []
added: 2026-12-22
---
Each line is a task of its own: split this file into one to-do per line before working on any (2026-12-22).

- The owner settles the licence of the scene art in assets/scenes/SOURCES.md; the website shows six of these pictures.
- Phone shortcuts and votes are not dropped when the page is hidden.
- Phone tokens past 64 or 8192 bytes are dropped silently.
- Whole room view: side handles, snapping and arrow keys.
- Closing lumap within 40 s leaves a page open.
- The phone has no Take it off button for a test card or tool.
- Reduced motion does not reach room effects.
- A second untouched pet tile reuses the first pet.
- depth.rs: the camera average lacks +0.5.
- query_value does not percent-decode screen ids.
- A phone set to always is not told when it is stopped at the computer.
- Show it beside a surface's content starts at once in a sent show too.
- /lab/ui/tree gives window titles while the picker is open.
- Reopening a web page adds a new source each time.
- A film cut off with ffmpeg exit 0 is not reported.
- Stage and whole-room views have no mark for missing content.
- The big moment has no command palette entry.
- eframe is built without its clipboard feature, so Copy link may never reach the Windows clipboard.
- Layered looks and films together can still pass three flashes a second.
- No OSC or MIDI address for the turn time.
- Paste of files is Windows only.
- No Reset look in the tile menu or on the phone.
- Dragging a surface's body sticks to snap lines (app/handles.rs).
- The framing advice before a scan names the real fault (an upright phone reads as Blocked, a burnt wall as Cut off).
- A renamed display drops the kept sightings (sighting.rs).
- docs/images/steps/golive.png is old.
- The Home Assistant token moves into the computer's password store.
- startup_plan.rs and lab/rig.rs read camera.device directly and may ignore the Main role.
- Beam dimming (never called 'Eye-safe': D1, somebody-is-in-the-light) is off during a party; a party ignores the show's Master and music volume.
- todo/room-effects-read-live-information.md still names the removed suggest_text_bands (light-gallery-night and tool-last-line-you-can-read were reworded 2026-12-22).
- settings.rs and docs/rig/scan.md disagree on 15 s or 20 s for setting the camera.

## Docs & ADRs to update

- Each split task names its own.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: 'Eye-safe beam dimming' reworded to 'Beam dimming' (D1). The party item is a safety item: split it out at priority 1 when this bundle is split.
