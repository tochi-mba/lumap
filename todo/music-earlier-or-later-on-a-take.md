---
id: music-earlier-or-later-on-a-take
title: A slider on a finished film moves its music earlier or later
status: open
priority: 3
area: recording
files: [crates/lumap-sources/src/recorder/sound.rs, crates/lumap-sources/src/recorder/beats.rs, crates/lumap-app/src/editor/panels/steps/record_cut.rs]
depends: []
added: 2026-12-15
---
What is left of camera-delay-measures-itself. The delay of each camera is now kept and used for its own film, and the sync flash measures it, but a film that is out of step anyway cannot be mended. Wanted: Music earlier / Music later on a take, which lays the same clips again (they are kept in the beat map beside the film) under the film's own pictures, without encoding the pictures again, in place of the sound that is in it. Done when a test moves the music of a take by 200 ms and the pictures are the same bytes.
