---
id: display-found-after-sleep
title: A projector whose display slept at start is found again
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/displays.rs, crates/lumap-app/src/editor/state/readiness.rs]
depends: []
added: 2026-12-09
---
On the rig the scan refused with 'No projector is on a display yet' while the projector window was open on Display 2; only Go live > 'Place on free displays' fixed it. The show files had saved the display name with one leading backslash instead of two, so unplaced_projectors never matched it. Done: a saved placement matches its display by name ignoring leading backslashes, or by position and size when the name differs; the scan places a lone unplaced projector on the only free display itself, as the Go live fix does; a test with the short name.
