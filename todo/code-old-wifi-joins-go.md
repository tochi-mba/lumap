---
id: code-old-wifi-joins-go
title: One way to join a camera's Wi-Fi is left in the code
status: open
priority: 3
area: camera
files: [crates/lumap-sources/src/live_input/actioncam_wifi.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** In `actioncam_wifi.rs` no caller outside tests was found for `plan_join`, `joined_cameras`, `join_network` and `joined_wifi_cameras`. `plan_wifi_join` and `join_network_with_password` are the ones the app uses. The older note counted seven; check the rest of the file.

**What a person meets.** Nothing.

**Done looks like.** The unused ones go. Tests that pin a rule worth keeping (never take the only adapter, never leak a password) move to the function that is used. `cargo xtask ci` passes on Windows too, where the real calls are compiled.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- None expected; ADR 0002 if it names one of them.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, crew4-code-old-wifi-joins-go): Written 2026-12-22, not built or run: see docs/plans/untested/code-old-wifi-joins-go.md
