---
id: multicam-actioncam-wifi
title: Join an action camera on a chosen Wi-Fi adapter without breaking the main camera
status: open
priority: 2
area: camera
files: [crates/lumap-sources/src/live_input/mod.rs]
depends: [multicam-actioncam-backend]
added: 2026-12-08
---
Platform code behind live_input: list ActionCam_* networks and adapters, join through netsh wlan (no unsafe), fall back to 'join it in Windows yourself'. Pick the adapter that is not carrying the main camera or the internet and say what joining costs before doing it (Sightline's AdapterAdvisor wording); refuse when the only adapter carries Main. Two action cameras need two adapters (both are 192.168.100.1). Update docs/platforms.json. See docs/plans/multi-camera.md.
