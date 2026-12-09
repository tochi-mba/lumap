---
id: video-lag-under-load
title: A film that falls behind under CPU load must say so
status: open
priority: 2
area: sources
files: [crates/lumap-sources/src/video/mod.rs]
depends: []
added: 2026-12-09
---
On the rig, with six render processes on an 8-core machine, a 130 s 1920x1080 film played on the wall at about half speed: at 125 s the wall still showed what the film has at about 60 s, while /lab/state reported content[].behind 0.0 and the editor fps fell to 25-35. The show was wrong and nothing said so. Done: behind measures the film's position against the cue clock (wall time since play), it rises when decode cannot keep up, the status bar and the lab state show it, and a test with a slowed fake decoder proves it. Consider dropping frames to hold the clock rather than slowing down.
