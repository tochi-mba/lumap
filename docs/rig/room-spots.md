---
updated: 2026-12-21
related: [projectors.md, alignment.md]
---
# Room spots

Save how the projectors fit a room, and bring it back later or on another computer.

## Saved room spots, export & import

Move a projector to a second shelf or venue without losing your calibration:

- **Save spot** (*Tools ▸ Mappings ▸ Save current spot…* in Design, *Saved room spots* under
  Layers, or *Menu ▸ Room mappings*) saves your projector placements, edge blends, surface shapes,
  masks, pins and companion camera scans as a named `.lumap-map.toml` under lumap's config folder
  (`mappings/`).
- **Recall a spot** in one click from *Saved room spots*, *Tools ▸ Mappings*, or the welcome
  screen's *Start from a saved spot* card. When applied to an open show, surfaces keep their
  existing content assignments by id; new surfaces pick up a default grid/source. The spot's
  scans are copied whole into the show: a saved show gets each in a new folder of its own in its
  scan folder, so recalling another spot brings nothing of the first along and Undo finds the
  scans the show had; a show with no file keeps its copy in a waiting folder of its
  own until its first save brings it beside the show. Whatever the show then does to its scans
  (a camera moved or turned, a close-up scan) changes its copy, never the saved spot.
- **Export & Import** (*Export mapping…* / *Import mapping…*, dropping any `.lumap-map.toml` file onto
  the window, or `lumap export-mapping` / `lumap import-mapping` / `lumap mappings` on the CLI) packages
  a `.lumap-map.toml` alongside its `<name>.scan/` folder so you can back up or share room setups.
  A spot keeps each scan whole, with its error map and the extra cameras' views.
  Saving a spot again copies its scans beside the old ones and swaps them in only once the copy
  is whole. A spot is never saved over the folder holding the scans it saves, nor over the open show's own scan folder (a map exported beside its show
  under the show's own name, whatever scans it includes): lumap refuses and leaves everything
  as it was, so save it under another name, in another folder, or save the show first.
  If you put the projector back nearly where it stood, recall the spot and run *Check alignment* to
  snap every corner back onto the real edges.
