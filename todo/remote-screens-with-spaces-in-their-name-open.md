---
id: remote-screens-with-spaces-in-their-name-open
title: A shared screen whose id has a space or an accent works from the phone
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/auth.rs, crates/lumap-session/src/state/window_remote/mod.rs, crates/lumap-control/assets/remote-window.js]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `remote-window.js` sends `encodeURIComponent(screen)`. `query_value` in `web/auth.rs` gives back the raw text without decoding it, and the window code compares that with the screen's id. An id with a space or a letter outside ASCII never matches.

**What a person meets.** The phone lists the screen and then says "That screen is not on the wall any more." while it is on the wall.

**Done looks like.** `query_value` decodes percent signs (and refuses broken ones) for every reader; check each caller, tokens too, so nothing is decoded twice. Tests: the route is asked for a screen called "living room" and one with an accented letter and answers with its picture; a broken `%zz` is refused with no panic.

**UI/UX.** No new control and no new words: the phone does what it already promises. Nothing of this is ever drawn on the projector.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- None expected; `docs/interactive/phone-remote.md` if it warns about names.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
