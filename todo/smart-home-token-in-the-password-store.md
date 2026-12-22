---
id: smart-home-token-in-the-password-store
title: The Home Assistant token is kept in the computer's password store, not in a text file
status: open
priority: 2
area: security
files: [crates/lumap-session/src/this_computer.rs, crates/lumap-session/src/state/private_here.rs, crates/lumap-app/src/editor/panels/steps/smart_home_calls.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `this_computer.rs` keeps smart-home tokens as plain text in `this-computer.toml` in the settings folder. Camera passwords already go to the system's password store (`lumap_control::platform`, `state/private_here/camera_passwords.rs`, ADR 0002). `secrets-leave-the-show-file-and-the-rules-panel` is about shortcut and webhook keys only.

**What a person meets.** Nothing, until a backup or a shared folder hands out a token that opens their lights, locks and doors.

**Done looks like.** Tokens are saved in the store under an address, moved there once from the old file, and taken out of the file only when the store has them. Where there is no store, lumap says so and keeps the token for this run only, as camera passwords do. Tests with the fake store: an old file moves over; a store that refuses loses nothing; the file holds no token afterwards.

**UI/UX.** The field stays a password field labelled by its text. Under it: "Kept in this computer's password store." or "Kept until you close lumap: this computer has no password store." *Forget* takes it out. The token is never shown, logged, sent to the phone, given to the lab or drawn on the wall. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/ambient/automations.md`; add to ADR 0002 or a short one of its own.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
