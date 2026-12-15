---
id: start-create-projector-replaces-the-demo
title: Create a projector from the start page starts a show of its own, not the demo with one more projector
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/start.rs]
depends: []
added: 2026-12-15
---
Seen on the rig: with one projector plugged in, 'Create 1 projector(s)' on the start page kept the demo's 'right' projector, added 'projector-1', put both on Display 2 (the stage said 'Overlap 1920x1080 px') and left the show called 'Two projector demo'. Done: the button makes a new empty show with exactly the projectors found, each on its own display, named for what it is; the button reads 'Create 1 projector' or 'Create 2 projectors'; a UI test checks the outputs and the show's name afterwards.
