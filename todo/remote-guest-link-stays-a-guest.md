---
id: remote-guest-link-stays-a-guest
title: A guest's link can never become the full remote, and no screen hands the full one out
status: open
priority: 1
area: remote
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-control/src/web/auth.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-app/src/editor/panels/steps/bus.rs]
depends: []
added: 2026-12-15
---
Checked a second time in the code by the session that keeps this list. Half done: a guest's token
no longer excuses a wrong PIN. Still open: counting tries for each phone, a longer wait and a new
PIN after many, and the codes on screen that hand out the full remote.

What is wrong: **A guest's link can be turned into the full remote.** Seen in code.
`web/mod.rs:handle_pair` (360-408) takes a PIN and a token in one request. A right token makes the
request a success even when the PIN was wrong, and a success clears the count of wrong tries
(392); a failure is only counted when neither fits (400). So whoever holds a guest link can send
guess after guess with the guest token beside it and never be slowed. There are a million PINs; at
a hundred tries a second (my estimate, not measured) that is under three hours, and the PIN stays
the same until the remote is restarted. It always gives everything (385-387). *Fix*: when a PIN is
sent, judge the PIN alone. A token's success must not clear PIN failures. Count per phone address
first, so a stranger cannot lock the owner out either (today five wrong tries by anyone lock
pairing for everyone for 30 s, `auth.rs:13-14`), then in total, with a longer wait each time and a
new PIN shown on the computer after ten. Test: 20 requests with a guest token and wrong PINs end
in 429, and a right PIN from another address still works.

What is wrong: **The codes on screen hand out the full remote.** Seen in code. The picker starts
on *Full remote* (`controllers.rs:358`). The PIN that gives everything is printed in bold above
**every** code, the guest's too (`controllers.rs:311-318`), so each guest who walks up to scan
reads it. On the LIVE LOCK screen, where the party is, there is no choice at all: the code is the
full one, and the heading shows the full link with its secret even while folded
(`show_mode.rs:231-250`). The "Remote: on" health pill shows it on hover (`bus.rs:445`). *Fix*:
never print a token; show "Open on a phone" with the code; show the PIN only with the full link
and only after a click; put the role choice on the live screen and start it on Guest there.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.
