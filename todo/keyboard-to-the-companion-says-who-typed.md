---
id: keyboard-to-the-companion-says-who-typed
title: Words typed to the companion through the phone's keyboard say who typed them
status: open
priority: 1
area: security
files: [crates/lumap-control/src/web/roles.rs, crates/lumap-session/src/state/control_batch7.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by reading the code, not run, while writing companion-view-waits-for-a-person. POST /api/keyboard with target_kind companion is allowed to any Full or Room token (authorize_keyboard_or_clipboard in crates/lumap-control/src/web/trackpad_keyboard.rs), and crates/lumap-session/src/state/control_batch7.rs (KeyboardTarget::CompanionOneBox) hands the text to tell_companion_as as CompanionAsker::Phone, whoever sent it. The same token on /api/companion/tell with no paired phone is an outside AI, which may not say yes. So a program holding the link can type 'yes' through the keyboard route and approve what the companion asked first, which D12 forbids. It does not open the camera view: that needs a phone lumap knows by name. Wanted: the command carries who sent it (RemoteRole::asked in web/roles.rs wraps only the companion commands today), and an unpaired link is read as an outside AI here too. Done: a test posts a yes on /api/keyboard with a Room token and no paired phone while a question waits, and the question still waits; the same from a paired phone is answered. Security: built, tested and read by someone who did not write it before it lands.

## Docs & ADRs to update

- docs/interactive/phone-remote.md; CHANGELOG.md under Security.
