---
id: camera-says-the-truth-about-recording
title: Camera pill: a scan can leave no photo of the room behind, and kept photos can be deleted there
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/panels/camera_pill.rs, crates/lumap-session/src/scan/data.rs]
depends: []
added: 2026-12-22
---
The words are written (docs/plans/untested/camera-says-the-truth-about-recording.md): the mark
*Camera on* and the scan's own window say what a scan or a lab program keeps and where, the switch
has one name (*Turn the camera off* / *Turn the camera on again*) and the busy message holds no JSON.

What the audit had wrong, read from the code:
- A scan keeps more than one photo: `camera.png`, `photo.png`, `white.png`, `black.png`, `sharp.png`
  and a set for each extra camera (`ScanData::save` in `crates/lumap-session/src/scan/data.rs`).
- They are not spare copies: `ScanData::load` refuses a scan without `camera.png`, `white.png` or
  `black.png`. *Do not keep photos* as first described would lose the scan at the next start.
- There is a switch near it already: *Keep this scan's photos* (`scan/tape.rs`), off by default, with
  its own *Delete the photos*. It is about every pattern photo; a second switch must not be mistaken
  for it.
- The Borrow a Colour card is never drawn in a live show, so its "Locked while the show is live"
  line contradicted nobody. What a person met was "A show is running" after the show was over.

Left. It writes, loads and deletes a person's files, so it is built, tested and reviewed by a second
agent before it lands, never written first:
- *Do not keep photos*: a scan that leaves no photo on the disk, loads again without them, and says
  what cannot be done then (Wall Sim's room, finding edges again). A test looks in the scan's folder.
- *Show the photo* and *Delete the photos of your room* in the list under *Camera on*, asked once
  with the count, saying it cannot be undone.

Left too, and only words:
- A screen reader hears once that a scan began to keep photos and once that it ended: the list is
  only read when it is open, and the scan's window lies over the mark.
- *Light up my wall* scans in a window of its own, which does not say that photos are kept
  (`panels/first_light*`, another crew's while this was written).
- `docs/ordinary-names.txt` still lists *Camera busy*, *Mark it busy for another app*, *Release* and
  *Release it back to lumap*. One sentence in `docs/rig/camera.md` gives them as the old names, and
  the name check needs that sentence as long as the lines are there: delete both together.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-ab029401a2da6b41f): Written 2026-12-22, not built or run: see docs/plans/untested/camera-says-the-truth-about-recording.md
