---
updated: 2026-12-15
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
  existing content assignments by id; new surfaces pick up a default grid/source.
- **Export & Import** (*Export mapping…* / *Import mapping…*, dropping any `.lumap-map.toml` file onto
  the window, or `lumap export-mapping` / `lumap import-mapping` / `lumap mappings` on the CLI) packages
  a `.lumap-map.toml` alongside its `<name>.scan/` folder so you can back up or share room setups.
  If you put the projector back nearly where it stood, recall the spot and run *Check alignment* to
  snap every corner back onto the real edges.
