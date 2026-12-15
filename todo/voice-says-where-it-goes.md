---
id: voice-says-where-it-goes
title: Hold to talk says where the voice goes, and keeps it on the phone where the phone can
status: open
priority: 2
area: remote
files: []
depends: []
added: 2026-12-15
---
What is wrong: **"Hold to talk" does not say where the voice goes.** Page text seen in code; what
the browser does is from
[MDN](https://developer.mozilla.org/en-US/docs/Web/API/SpeechRecognition): some browsers send the
sound to a web service by default. lumap promises that nothing leaves unless the owner turned on
exactly that. *Fix*: ask the browser for on-device recognition (`processLocally`) where it has it,
else one sentence before the first use.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.
