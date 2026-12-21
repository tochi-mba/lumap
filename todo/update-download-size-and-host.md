---
id: update-download-size-and-host
title: The update download: exact size, the storage host, and no downgrade from the settings file
status: later
priority: 3
area: updater
files: [crates/lumap-session/src/update/worker.rs]
depends: []
added: 2026-12-21
---
Left as the owner's decisions after hardening the fetch (2026-12-21). Check the downloaded size against the release's stated size; whether to pin the storage host GitHub redirects to (updates stop when GitHub moves it); a hand-edited settings file can still point at an older release's matching URL and name, a downgrade; the installer is not signed.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
