---
id: widget-path-is-not-a-live-value
title: A phone or OSC cannot point a widget at any file
status: open
priority: 1
area: core
files: [crates/lumap-core/src/project/widget.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (core). A widget's file path is a live parameter (widget.rs 553-554; lumap-control web/roles.rs 93-100; lumap-sources widget/files.rs 457): a Show-role phone or network OSC can put any text file on the wall or point it at a network share. Take path and place out of WidgetConfig::apply and cap the read.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
