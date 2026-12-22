---
id: role-pin-lockout-is-shared-by-everyone
title: Five wrong role PINs lock PIN sign-in for every phone
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/phones.rs]
depends: []
added: 2026-12-21
---
Owner's decision (left from remote-keeps-a-place-for-the-owner, 2026-12-21). redeem_pin (phones.rs about 476-483) has one count for everyone: 5 failures lock role-PIN redemption for 30 s, so anyone on the Wi-Fi can keep it locked. Counting per address weakens the guard against guessing from many addresses; auth.rs pair_pin already counts per address and rotates the PIN after 10 failures. The owner's full link uses no PIN. Also: the 64 secure (https) connections keep no place for the owner.

## Checked against the bar (2026-12-22)

What is wrong, in plain words: a phone can join with a role PIN. After five wrong PINs from
anyone, nobody can use a role PIN for 30 seconds. So one person on the Wi-Fi who keeps typing
wrong numbers can keep every guest out for as long as they like. The owner's own full link uses
no PIN and is not affected.

Where it lives (seen by grep, 2026-12-22): `redeem_pin` in
`crates/lumap-control/src/web/phones.rs` (540 today); the other PIN, `pair_pin` in
`web/auth.rs` (328), already counts per address and changes the PIN after 10 failures; the
secure connections are under `web/tls/`; the owner's place is tested in
`web/owner_place_tests.rs` and `phones_owner_tests.rs`.

This needs the owner's decision first (the task says so). The choices, with what each costs:
A. Count per address, with a slower shared limit on top (for example 30 failures a minute from
   all addresses together, then 30 s). One person can no longer lock others out; guessing from
   many addresses is still slowed.
B. Keep the shared count but change the PIN after 10 failures, as `pair_pin` does. A guesser
   gains nothing; guests need the new PIN from the screen.
C. Leave it: a room is a small trusted network.
Recommended: A, with B's rotation after 10 failures per address.

UI/UX, whichever is chosen:
- The phone that is locked reads when it may try again: "Too many wrong PINs. Try again in 30
  seconds." with the seconds counting down, not a bare error.
- The owner sees it in Interactive, "Phone remote": "Someone typed a wrong PIN 5 times." and,
  if the PIN changed, "The PIN is now 4821."
- Also: of the 64 secure connections, one is kept for the owner, so a crowd cannot keep the
  owner's own phone out.

Done looks like: HTTP tests that five wrong PINs from one address do not stop a right PIN from
another, that the shared limit still trips, that the 65th secure connection from the owner's
phone gets in, and a page test for the countdown. This is what a phone may do: reviewed by
someone who did not write it. Guide: `docs/interactive/phone-remote.md`; CHANGELOG line.

Size: one change once the owner has chosen.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
