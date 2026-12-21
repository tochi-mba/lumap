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

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
