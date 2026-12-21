---
id: phone-remote-is-honest
title: The phone remote never loses what you type, and says who you are and what is lost
status: open
priority: 1
area: control
files: [crates/lumap-control/assets/remote.js]
depends: []
added: 2026-12-21
---
From the audit of 2026-12-21 (2.5 out of 5), first half. Live updates overwrite a half-typed note and a held slider; a removed or expired phone still shows the controls; GO does not name the next cue and there is no Back; opening the page during a game takes a seat; a player is never told their seat or colour and the drag pad is not on the page; a refused vote looks cast.

## Docs & ADRs to update

docs/interactive/phone-remote.md, then cargo xtask docs.
