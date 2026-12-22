---
id: remote-shortcuts-never-land-late
title: A shortcut pressed on the phone is dropped when the page is hidden, like every other press
status: open
priority: 2
area: remote
files: [crates/lumap-control/assets/remote-shortcuts.js, crates/lumap-control/assets/remote-wall.js, crates/lumap-control/assets/remote-link.js]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** When the page goes out of sight, `remote.js` calls `dropInFlight` (`remote-link.js`), which gives up every request that went through `droppable` or `pageFetch`. The shortcuts panel does not: `postShortcut` in `remote-shortcuts.js` uses `deps.fetch` or the bare `fetch`, and `remote-wall.js` mounts it without passing one. Votes are fine: `remote-play.js` hands the crowd pad `askLumap` and `pageFetch`.

**What a person meets.** Somebody presses a shortcut, the Wi-Fi stalls, they lock the phone. The shortcut can still arrive later and change the wall when nobody expects it. No other button on the page does that.

**Done looks like.** `remote-wall.js` passes `pageFetch` to `mountShortcutsPanel`. A test in `tests/remote/shortcuts.test.mjs` mounts the panel through the page's own wiring, presses a shortcut whose answer never comes, hides the page, and sees the request aborted; a second one presses while the link is down and sees that nothing is sent.

**UI/UX.** The phone says what it says for other presses: "This page went out of sight before lumap answered. Look at the wall." or "Not sent: waiting for lumap". No new control. Nothing appears on the wall.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/interactive/phone-remote.md`, if it says what happens to a press when the phone sleeps.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
