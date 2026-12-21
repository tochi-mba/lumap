---
id: a-walls-display-is-not-the-quiet-phone
title: The wall's own display is not the phone that gives way
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/phones.rs]
depends: []
added: 2026-12-21
---
last_seen moves only when verify_token runs, so a Room display holding one long event stream looks quiet. With the store full and no guests left, the owner's Allow removes it before any other Room phone. Refresh last_seen while a stream is open. Also: Allow, Remove and Party's over at the computer still write phones.json on the frame thread (after the store lock is released): move them to a writer thread.

## Docs & ADRs to update
docs/interactive/phone-remote.md if the rule changes.
