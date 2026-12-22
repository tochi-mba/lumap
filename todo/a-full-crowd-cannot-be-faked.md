---
id: a-full-crowd-cannot-be-faked
title: One phone cannot use up every place in the crowd vote
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/crowd.rs]
depends: []
added: 2026-12-22
---
Joining or watching without a cookie takes one of 256 crowd places per request, so a guest's script on the same Wi-Fi can fill the vote and shut others out (found in the review of the phone remote, by reading; older than that change). Limit new places per address and time, and free places never used to vote first; many real phones behind one address must still get in.

## Docs & ADRs to update

docs/interactive/phone-remote.md if what a guest sees changes.
