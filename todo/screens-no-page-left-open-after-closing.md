---
id: screens-no-page-left-open-after-closing
title: Closing lumap while a web page is opening leaves no browser window behind
status: open
priority: 3
area: sources
files: [crates/lumap-sources/src/live_input/web_page/opener.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `opener.rs` waits up to 20 s for a page's window (`WINDOW_WAIT`) and, once it gives up, watches for twice as long (`LATE_WAITS`) in `close_late` to close one that comes late. That runs on a thread of lumap, so it ends when lumap does. How the app waits for it on exit was not found: check that first.

**What a person meets.** Somebody opens a page on a surface, changes their mind and closes lumap within about 40 s. The browser then opens the page on the desktop and it stays there.

**Done looks like.** Closing lumap stops an opening page: nothing opens afterwards, or what opened is closed. lumap may not hang on exit for more than a second or two. A test with the fake browser and helper ends the opener while a page is on its way and sees the late window closed; a real check on Windows, since the window part runs only there.

**UI/UX.** No new control and no question on closing. If a window cannot be closed, the next start says so once: "A web page lumap opened may still be open in its browser." No address in that line. Nothing of this is ever drawn on the projector.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/design/screens.md`.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
