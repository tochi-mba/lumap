---
id: camera-password-inside-its-address
title: A camera's password written inside its address stays out of the show
status: open
priority: 1
area: security
files: [crates/lumap-core/src/project/camera_slot.rs, crates/lumap-app/src/editor/panels/steps/camera_wifi_netcam.rs]
depends: []
added: 2026-12-22
---
Read in the code on 2026-12-22 while checking the Wi-Fi camera guide; nothing was run.

**What is wrong.** `strip_url_credentials` and `redact_url` in `crates/lumap-core/src/project/camera_slot.rs` (lines 185-262) know a password in two places of a camera's address: before the `@`, and in a query part called `password`, `passwd`, `pwd` or `pass`. Some cameras have it elsewhere: in the path, or under another name. Such an address is saved in the show as typed (`camera_wifi_netcam.rs` 324, `camera_slots.rs` 708, `camera_slots_wifi.rs` 481), and is shown on the camera's row and in **Copy probe report**. A query password that is known is replaced by `***` in the address, so that camera cannot open.

**What a person meets.** They send a show to a friend with the camera's password in it. The guide warns of it today.

**Done looks like.** The names the makers' own booklets use are collected and known in the path and the query. What cannot be known is asked: when an address looks as if it holds a login, the form says that the address is saved in the show. A camera whose password can only be sent in the address still opens, with the password from memory or from this computer's password store put back in at the last moment.

**How it is proved.** Tests in `camera_slot.rs` with made-up addresses of each form; a test that adds one through the form, saves the show and finds no password in the file, the row or the report; a loopback server that gets the whole address when it is opened.

Secrets and the show file: built, tested and read by a second reviewer before it lands.

## Docs & ADRs to update

- `docs/rig/action-camera.md`: "The password of a network camera".
- `CHANGELOG.md` under Security, and `docs/reference/whats-new/0-16.md` (under 0.16.1).
- ADR: only if the show file's format changes.
