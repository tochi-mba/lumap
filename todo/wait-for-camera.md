---
id: wait-for-camera
title: Wait for the camera's first real picture
status: open
priority: 2
area: app
files: []
depends: []
added: 2026-12-09
---
The phone camera sleeps and sends black or a padlock; scripts wait until a photo is real. Done: anything that needs the camera (scan, checks, recording) waits with a clear 'wake the phone and open its camera app' and starts by itself when a real picture comes.
