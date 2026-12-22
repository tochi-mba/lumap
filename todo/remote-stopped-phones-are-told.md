---
id: remote-stopped-phones-are-told
title: A phone that was always allowed is told when the computer stops it
status: open
priority: 2
area: remote
files: [crates/lumap-session/src/state/window_remote/mod.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `stop_window_phones` clears `always` first and then calls `end_every_yes`, which tells only the phones that hold a yes right now (`grants`) and the one that is asking. A phone set to always allowed that holds no yes at that moment hears nothing.

**What a person meets.** The person at the computer stops all phones. Someone on the sofa keeps pressing and finds out one refused press later.

**Done looks like.** Every phone that loses its *always* is told once. A test sets a phone to always, stops the phones through the real button, and reads what that phone is told; a phone that was never allowed is told nothing.

**UI/UX.** The phone shows the sentence phones get today when they are stopped (`ERR_STOPPED`), and its button goes back to asking. The computer's line stays: "No phone can use a window or open a page now." Nothing of this is ever drawn on the projector.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/interactive/phone-remote.md`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
