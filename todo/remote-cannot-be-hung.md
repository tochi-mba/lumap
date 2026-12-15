---
id: remote-cannot-be-hung
title: No phone on the Wi-Fi can hang the remote, and Stop remote never freezes lumap
status: open
priority: 1
area: remote
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-session/src/state/control.rs]
depends: []
added: 2026-12-15
---
Checked a second time in the code by the session that keeps this list.

What is wrong: **One device on the Wi-Fi can stop the remote, and then "Stop remote" freezes
lumap.** Seen in code. The server has one thread (`web/mod.rs:684-689`). It reads up to 64 KB of
body **before** it looks at the token (554-560; the check is at 583), and tiny_http 0.12 sets no
time limit on reading and hands bodies over 1024 bytes through unread. A device with no token that
announces a 2 KB body and never sends it holds that thread for good: every phone's taps wait. It
need not be malice: a phone that drops off Wi-Fi in the middle of a longer post does the same
until the connection dies. Then `Drop for RemoteServer` (856-865) waits for that thread on the
drawing thread (`control.rs:547`, `self.remote = None`), so pressing **Stop remote**, or closing
lumap, hangs the editor and the show with it. The companion picture is also sent from that one
thread (603-607), so a phone leaving mid-picture may do the same (suspected). *Fix*: token first,
body second; small bodies only for POSTs that need them; four workers like the lab has; a 5 s
limit on the whole body (read on a worker, give up and close); and never join on the drawing
thread: signal, unblock, let the thread end by itself. Tests: a socket that sends half a body does
not delay another phone's GO; dropping the server returns within 200 ms while that socket is open.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.
