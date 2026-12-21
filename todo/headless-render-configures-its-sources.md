---
id: headless-render-configures-its-sources
title: lumap render hands the project to its sources before drawing
status: open
priority: 2
area: app
files: [crates/lumap-app/src/cli.rs]
depends: []
added: 2026-12-21
---
cli.rs about 220 and 258 (lumap render): SourceSet::open then sources.poll(), never sources.sync(&project), so configure_project never runs: a Last Light or Borrow a Colour solid draws plain and a solid's soft-light settings are ignored in a headless render (older than 2026-12-21; found reading why the Last Light room tests failed). Add the sync after open. Rendering change: check the goldens and gpu_matches_software_oracle, and get it reviewed.

## Docs & ADRs to update
None unless README renders change.
