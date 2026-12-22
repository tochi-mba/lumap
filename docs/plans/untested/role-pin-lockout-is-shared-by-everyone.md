# role-pin-lockout-is-shared-by-everyone: wrong role PINs make only the phone that types them wait

A dangerous kind (tokens, phone links). **Nothing here has been compiled or run.** It must not land
before a second reader has read it and the commands below pass.

What was chosen, and why (the rule is at the top of `phones/pin_guard.rs`):

- Counted by address, and apart for a phone that proves a Full, Show or Room link. A guest or game
  link is in everybody's hands, so it counts as no link. A cookie of a phone that is not in yet is
  not counted by: it can be thrown away.
- Every 5th wrong PIN: a wait of 30 s, then 1, 2, 4 and 8 minutes. Same steps as the session's PIN.
- More than 30 wrong PINs in a minute from everybody: each further one makes *its own* address wait.
  Nobody waits for somebody else's. The Full link is left out of this both ways.
- At most 1024 places remembered per kind of link, each for 15 minutes.

## Files changed

- `crates/lumap-control/src/web/phones/pin_guard.rs` (new), `phones.rs`, `batch7_routes.rs`, `mod.rs`
- `crates/lumap-control/src/web/auth.rs`: `pair_pin` says how long the wait is, so the session's PIN is
  refused in the same words with the same time. Its counting is unchanged.
- Tests: `web/pin_wait_tests.rs` (new), `web/phones_owner_tests.rs` (`http_from`), `phones/tests.rs`; one
  argument more in `lumap-session/src/state/window_remote/tests.rs` and
  `lumap-app/src/editor/ui_tests/web_page_tests.rs`
- `docs/interactive/phone-remote.md`, `CHANGELOG.md`, the to-do

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-control --all-features` (every pairing test matters here), of which new:

- over the socket, `pin_wait_tests`:
  - `a_guests_wrong_pins_make_only_that_guest_wait_and_say_until_when`: before, the second guest's
    right PIN was refused, and there was no `retry_after`.
  - `the_owners_pin_for_this_phone_gets_in_whatever_a_guest_at_the_same_address_types`: before, the
    owner's right PIN was refused.
  - `guessing_from_many_addresses_is_slowed_and_a_new_phone_still_gets_in`: before, the new phone was
    refused, and the 40th address was not slowed.
- with a clock of their own, `phones::pin_guard::tests` (6): the steps, the rush, the links, the cap
  on memory, a clock set back, the words.

Then `cargo nextest run -p lumap-session --all-features -E 'test(/window_remote/)'`,
`cargo check -p lumap-app --all-features --tests`, and
`cargo clippy -p lumap-control --all-features --all-targets -- -D warnings`. `cargo xtask docs`: the
generated `site/docs` pages need regenerating.

## To check by hand in the app

- On one phone type six wrong PINs: it says "Too many wrong PINs. Try again in 30 seconds." On
  another phone type a right one meanwhile: it is in.
- On the owner's phone, in by the full link: More, This phone, type the PIN from the computer.

## To check on the real rig

- The same over https (the relay passes the phone's address on).

## Least sure of

Attack cases thought of, and what happens:

- **Phones behind one router share an address.** A guest there who types wrong PINs makes the other
  guests there wait too (never the owner's phone or a Room or Show phone). lumap has nothing else to
  tell phones apart by before they are in. On the room's own Wi-Fi each phone has its own address.
- **The owner's phone with no link yet, behind the same router as a guesser**, waits with the guests.
  The way in: scan the full link's code first, then type the PIN under This phone.
- **Many addresses.** 254 of them get about 1600 guesses in a PIN's 10 minutes, about 1 in 600 for
  one PIN. 1024 get about 5400, about 1 in 185. Several unused PINs at once multiply that.
- **More than 1024 addresses with a wrong PIN within 15 minutes**: a new address without a link of the
  house is told to wait. This is the one case where guests lock others out; the alternative was to
  forget an old address and so let guessing go on without end.
- **Taking over the owner's address** gains nothing without the owner's link.
- **A Room or Show link** guesses with counts of its own, and is in the overall limit.
- **The session's own PIN** ("Hold to show PIN") is as it was: per address only, and changed after 10
  wrong PINs from everybody, so a guest can make the owner read it again. Every wrong role PIN counts
  there too, and a right session PIN still counts as one wrong role PIN for its address.
- The owner at a guesser's address who mistypes is told to wait by the session PIN's count, though the
  right role PIN is let in at once.

Lines most likely not to compile or pass: `server.tls_relay_port` in
`pin_wait_tests.rs` (a private field of an ancestor module); `pub(in crate::web) use` of a function in a private module; the
`map_err` in `redeem_pin` while `s` is a guard.

## Left on the to-do

- For the phone page's writer, `assets/remote-link.js`: when `/api/pair` answers with `retry_after`, count
  it down each second in `#pin-error` and in the name form's line: "Too many wrong PINs. Try again in
  N seconds." (one second: "1 second"; from 120 seconds up: "N minutes", rounded up), with the button
  off until 0, then "You can try again now." Without that change the words still show, standing still.
- The owner's line on the computer, and a place for the owner among the 64 secure connections.

## Second reading 2026-12-22

By an agent that did not write it. Nothing was compiled or run in Rust; `node --test tests/remote/*.mjs`: 227
pass. The odds are from replaying the two rules in a small script, greedy guessing, a fresh start.

**The odds** (PINs are 6 digits, a million of them; a right one may give the Full role):

| In 10 minutes | Role PIN | Session PIN |
|---|---|---|
| one address | 25 guesses, 1 in 40 000 | 25, 1 in 40 000 |
| one address that also holds the Room link | 50, 1 in 20 000 | 25 |
| 254 addresses | about 1400 to 1600, 1 in 600 to 730 | 6350, 1 in 157 |
| 254 addresses that also hold the Room link | about 2650 to 2850, 1 in 350 to 380 | 6350 |

Before this change a role PIN gave everybody together 100 guesses, 1 in 10 000. So this change is weaker against
many addresses, as the to-do foresaw. The session PIN beside it was weaker still already, and one typed PIN is
tried against both.

"About 1600 guesses" and "changes after 10 wrong tries" are both true, of two PINs: the role PIN never
changes; the session PIN does, and that does not slow a guesser, as each guess is 1 in a million either way.
1 in 600 is too much for the Full role. Waits cannot mend it without letting a guest lock the owner out;
two digits more do, for both PINs: to-do `pairing-pins-of-eight-digits`, for the lead's yes.

**Checked:** a waiting phone's PIN is not looked at, so a wait says nothing about it; the comparison is `ct_eq`
over every PIN, and no answer names a role before the PIN is right. A right PIN when no more phones fit is
told apart (503), but it is used up, as before. No forwarded header is read anywhere; the address is the socket's, or the
one lumap's own https relay names on 127.0.0.1, which only a program on this computer could forge. The server listens on
IPv4 only, so nobody has addresses without end; if IPv6 comes, `PinFrom` must count by /64.
At address 1025 only new phones with no link wait, for role PINs only: the QR code and the session PIN still let them in.
There is always a way in from the computer: scan the full link's code. The page does not say so while it waits; for
the page's writer, with the countdown.

**Fixed:** the top of `pin_guard.rs` said nobody can guess a PIN, and left out what a link adds.

**For the lane, first:** `cargo check -p lumap-control --all-features --tests`, then the commands above. Most likely to fail
to compile: `pub(in crate::web) use` in `phones.rs`, `[192, 0, 2, 1].into()` as an `IpAddr` in the tests, and
`redeem_pin`'s one argument more in the two other crates.
