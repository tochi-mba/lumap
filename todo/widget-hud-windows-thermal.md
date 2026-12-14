---
id: widget-hud-windows-thermal
title: System HUD: a temperature and a graphics load on more machines
status: open
priority: 3
area: ambient
files: [crates/lumap-sources/src/live_input/telemetry.rs]
depends: []
added: 2026-12-14
---
On Windows the HUD reads CPU, memory, disk and the GPU Engine counters; there is no temperature (MSAcpi_ThermalZoneTemperature needs admin) and macOS reads nothing. Find a no-admin temperature on Windows and a macOS reader (host_statistics via a child like vm_stat and iostat), keeping it inside live_input. Done: readings on both, parsers tested with literal output, docs/platforms.json updated.
