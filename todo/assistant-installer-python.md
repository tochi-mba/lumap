---
id: assistant-installer-python
title: Assistant: the installer bundles Python and the assistant
status: open
priority: 2
area: assistant
files: [installer/build.ps1, installer/fetch-ffmpeg.ps1]
depends: []
added: 2026-12-08
---
Assistant plan PR 5: fetch-python.ps1 (pinned embeddable 3.12 plus sha256), pinned wheels into {app}/assistant, smoke test runs python -m lumap_assistant --version, licence notes.
