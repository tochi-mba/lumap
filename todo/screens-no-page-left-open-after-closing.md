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

Note (2026-12-22, worktree-agent-a21a2d98b72346c7d): Read in the code, nothing changed or run. (1) lumap does wait on exit: event_loop.rs drops the app, and Drop for WindowRemote (window_remote/pages.rs) waits up to CLOSE_WAIT (3 s) for the page on its way, then calls Coming::stop, then up to 3 s more for the closes, so up to 6 s, over the second or two asked for here. (2) Because it waits before it stops, a page still being checked can start the browser during those 3 s; stopping first means nothing starts, as open_now looks at stopped just before it starts the browser (but for the instant between that look and the start). (3) But a browser already started then has only the opener's own thread to close its window, and that thread ends with lumap: Coming has no way to say 'the browser was started' or 'the late window is dealt with', so Drop cannot tell what it still has to wait for. (4) A page that already failed, or that a person stopped (give_up_opening), is no longer in Pages::opening while the opener's thread still waits for its window (up to 20 s in find, then up to 40 s in close_late), so Drop does not know of it at all; the second is the very case above, somebody who changes their mind. The fix therefore starts in opener.rs: Coming says started and finished, a stop reaches find() and close_late, the opener keeps the ones that are not finished, and Drop stops first and then waits at most 2 s for them. What is still open after that needs the sentence at the next start, so a mark kept on this computer (no address). It runs and closes a program: build and review it, not written-first.
