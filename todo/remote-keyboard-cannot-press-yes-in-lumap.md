---
id: remote-keyboard-cannot-press-yes-in-lumap
title: A program cannot press Yes in lumap's own window through the phone keyboard or trackpad
status: open
priority: 2
area: security
files: [crates/lumap-session/src/state/control_batch7.rs, crates/lumap-control/src/web/trackpad_keyboard.rs]
depends: []
added: 2026-12-22
---
Found in the second reading of keyboard-to-the-companion-says-who-typed, 2026-12-22 (decision D12: a program is not a person). `/api/keyboard` with `target_kind` `active_window` types into whatever window of the computer has the focus, and `/api/trackpad` moves and clicks its pointer. Both are off until the owner turns on *Allow remote keyboard* or *Let phones move the pointer*. While one is on, a program that holds the token (Full or Room for the keyboard, Full for the trackpad) can type "yes" letter by letter into the companion's box in lumap's own window, or click *Yes* there, and lumap takes that for the owner at the computer.

Decide and build one: only a remembered phone (`RemoteRole::companion_asker_for`) may use these two; or lumap refuses them while its own window has the focus; or the owner's switch says plainly that whoever holds the link can then answer for them.

Done: a program with a bare token cannot answer the companion's question through either road, a test proves it over the real socket, and the switches' words say who may use them.

## Docs & ADRs to update

- User documentation pages: `docs/interactive/phone-remote.md`.
- UI copy, glossary & validation: the two switches' words in lumap.
- Architecture Decision Record (ADR / Plans): none expected.
