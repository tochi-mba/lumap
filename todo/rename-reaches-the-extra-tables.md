---
id: rename-reaches-the-extra-tables
title: Renaming a surface or source reaches the tables kept outside the typed project
status: open
priority: 2
area: core
files: [crates/lumap-core/src/project/rewrite.rs]
depends: []
added: 2026-12-21
---
rewrite_surface_id and rewrite_source_id cover every typed field (review of 2026-12-21), but not the untyped tables in project.extra: cast_rules (CastRuleOverride.surface_id), bedside_dock (PathLightConfig.surfaces), sketchpad (SketchConfig.allowed_surfaces, SketchStroke.surface_id), wall_buttons (WallButton.surface_id), borrow_colour (solid_source_id), widget_controls (WidgetControlDeck.surface_id), and session-side keys such as surface_zones. A rename, by hand or the automatic one of own show- things on open, leaves those pointing at the old name.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice.
