---
id: fake-camera-names-stay-fake
title: check-secrets refuses a real camera's Wi-Fi name and hardware address
status: open
priority: 3
area: xtask
files: [xtask/src/secrets.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. Two of the owner's cameras were named with their hardware addresses in tests, docs and the site until 2026-12-20 (replaced with made-up values). Add the shapes (a twelve-hex-digit suffix on a camera SSID, a BSSID that is not locally administered) to check-secrets, and take the owner's home path out of the four ignored tests and three docs that hold it.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
