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

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `MAX_CROWD_SLOTS = 256` and `slot_for` in
`crates/lumap-control/src/web/crowd.rs`; the routes are parsed in `handle_crowd_route`,
`parse_vote`, `parse_cheer` and `parse_watch` there. The page side is tested by
`tests/remote/crowd.test.mjs`. The guide's paragraph on limits is "How many phones" in
`docs/interactive/phone-remote.md`.

What is wanted, in plain words: a place in the crowd is given to any request that names a new
phone id. One script can name 256 ids in a second, and then real guests are told nothing and
their votes do not count.

Done looks like:
- A test sends 300 watch requests with 300 made-up ids from one address through
  `handle_crowd_route` (the real way in) and then a vote from a new phone at another address:
  that vote is counted.
- A test with 40 phones behind one address (a home router) all get a place.
- A place that never voted or cheered is the first to be given away when the crowd is full.
- The limit is a number at the top of `crowd.rs` with a comment that says why.

UI/UX:
- A guest who is turned away must be told, on the phone, in words: "The crowd is full for a
  moment. Try again in a few seconds." with the page trying again by itself, never a silent
  dead button. A vote that could not be counted already comes back with a reason: use the
  same band.
- The owner sees nothing new unless it happens: then one line on the remote card, "Many
  joins came from one phone and were held back", with no action needed.
- Nothing appears on the wall. Works the same in a show.
- Remote page controls keep their names for screen readers (`tests/remote/` checks them).
- Docs: the "How many phones" paragraph; CHANGELOG under Fixed.

Size: one change.

## Docs & ADRs to update

docs/interactive/phone-remote.md if what a guest sees changes.
