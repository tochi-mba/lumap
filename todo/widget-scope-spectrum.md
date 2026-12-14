---
id: widget-scope-spectrum
title: Audio scope: a real spectrum from the sound
status: open
priority: 3
area: ambient
files: [crates/lumap-sources/src/widget/media.rs, crates/lumap-sources/src/widget/live.rs]
depends: []
added: 2026-12-14
---
The Audio scope draws from the beat bus (envelope, bass, beat phase) and a loudness history, not a spectrum, so the radial bars are a shaped history rather than frequency bands. Carry a small band analysis (8 to 32 bands) on AudioPulse or a sibling from where the beat bus is fed, and draw radial and oscilloscope from it. Done: bands on the bus, the scope tests still pass, a test that a pure low tone lights the low bands.
