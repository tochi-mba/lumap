---
id: docs-troubleshooting-requirements
title: Troubleshooting by symptom, a system requirements page and how to get help
status: open
priority: 2
area: docs
files: [site/docs.html, site/index.html, docs/manual.md, docs/recording.md, docs/platforms.json, crates/lumap-app/src/logging.rs, README.md]
depends: []
added: 2026-12-14
---
From the docs review of 2026-12-14.

What is wrong:
- "Show-Day Troubleshooting" in `site/docs.html` has five entries, and three are for people
  writing games (Unity's clear flags, the DualShock lightbar mode, sharing a project file).
  What an operator runs into is in the manual, but as sentences inside long explanations: a
  video that will not play, a camera that will not start, a phone remote that will not open.
- There is no requirements page. `site/index.html` says "Windows 10 and 11, 64-bit" and one
  FAQ answer says "Anything with a Vulkan or DirectX 12 driver". Nothing says what the
  machine needs for two projectors and a camera, or which cameras work.
- Nothing says how to ask for help or what to send.
What the others do: Photoshop's help front page has a "Troubleshoot" block ("Known and fixed
issues", "GPU and graphics driver issues", "Scratch disk is full errors") next to "Technical
requirements"; Resolume has a Troubleshooting section of 14 articles and a "Tech Specs"
page; MadMapper has "15. Troubleshooting", "Requirements", "Getting Support" and a long FAQ.

Changes:
1. `docs/troubleshooting.md` (several pages once `docs-manual-split-by-workspace` lands),
   organised by what the reader sees. Each entry: the symptom in the reader's words and, where
   the app shows a message, the exact message; the likely causes, most likely first; the fix
   as steps; a link to the page about it. Take the messages from the code, not from memory.
   At least:
   - Projectors: nothing on the wall; the window opened on the wrong display; the wall shows
     the Windows desktop; the picture is mirrored or upside down; a seam shows where two
     projectors overlap; the displays went to sleep or the computer locked; a projector was
     bumped.
   - Content: a surface is magenta; a video will not play (ffmpeg not found, where lumap
     looks, `LUMAP_FFMPEG`); no sound (ffplay missing, the mixer cannot open an output);
     stutter and the "The computer is busy: playing at N fps" warning; a Spout sender is not
     found.
   - Camera and scan: "Starting the camera" never ends; Windows camera privacy; a phone that
     is locked, asleep or hot; a black picture; the scan stops at aiming; the scan fails in
     daylight; outlines land beside the real edges.
   - Control: a MIDI controller is not listed or stops answering; OSC messages do not arrive
     (port in use, firewall, DS4Windows on 9000 or 9001); the phone remote's page will not
     open (wrong network, a VPN, the firewall, the Remote network picker), asks for a PIN, or
     the phone's screen sleeps.
   - Files and updates: a show will not open (`lumap validate`, `lumap migrate`); recover an
     autosave; media moved; an update will not install.
   - After a restart the room did not come back.
   - Each line of the go-live check, linking to the table on the go-live page.
2. `docs/requirements.md`: operating system; graphics (Vulkan or DirectX 12) and how many
   projectors per graphics output; what was measured on a real machine for one and for two
   projectors with a camera (state the machine and the numbers; do not guess); cameras that
   work and what a phone as a camera needs; the network the phone remote needs; disk space
   for recording; what the installer brings (ffmpeg) and what it does not; what is not
   supported yet, read from `docs/platforms.json`.
3. "Get help": where the log file is (read it from `crates/lumap-app/src/logging.rs`), what
   to attach to an issue (the `.lumap.toml`, the output of `lumap validate`, a frame from
   `lumap render`, the log), and the reminder to take the camera's device name out of a
   project file before sharing it. Link GitHub issues.
4. The FAQ on `site/index.html` opens, expanded, on "Do I have to re-map my game inside Unity
   for slanted walls?". Put the questions a newcomer asks first (what do I need, do I need a
   camera, which projectors work, is it free, does it phone home) and move the two developer
   questions to the Developers area.
5. A "Troubleshoot" block on the docs front page with the five most common entries.

Done looks like:
- Every quoted message is a string that exists in the code (the PR lists file and line for
  each).
- The requirements page states only what was measured or what the code enforces.
- The docs front page shows Troubleshoot and Requirements without scrolling past developer
  material; `python scripts/check_site.py` passes.
