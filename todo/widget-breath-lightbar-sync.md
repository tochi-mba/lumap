---
id: widget-breath-lightbar-sync
title: Breath pacer drives the DS4 lightbar
status: open
priority: 3
area: ambient
files: [crates/lumap-sources/src/widget/wellness.rs, crates/lumap-session/src/state/control.rs]
depends: []
added: 2026-12-14
---
wellness::breath_at(mode, t) already gives (stage, phase, glow) for the Breath pacer. Offer a lightbar mode 'breath' that follows the first Breath pacer on the wall, so a held controller swells and dims in time. Done: a lightbar mode, a test that the lightbar level follows breath_at, a line in docs/ambient.md.
