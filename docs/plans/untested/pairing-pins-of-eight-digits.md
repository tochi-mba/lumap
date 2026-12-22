# pairing-pins-of-eight-digits: both PINs that let a phone in are 8 digits

**THE DANGEROUS KIND (PINs, phone links).** Written by reading; **no Rust line here has been compiled or
run**. The page tests were run. It stands on `only-a-person-lets-a-phone-in`. The lead said yes to 8 digits.

- One maker for all three places, `fresh_pin` in `auth.rs`. It draws from the operating system
  (`getrandom`), as the tokens do. Was it seeded before? The session's PIN and its change came from the
  system; so did a role PIN, but if the system had failed, that one was worked out from a counter anybody could
  guess. Now all fall back to the clock, as tokens do.
- A PIN is compared without its spaces, on the phone and in lumap. Six digits are never right: the
  comparison is of all eight.
- On the computer: "1234 5678", at 32 points. On the phone: the field takes 8 digits and says so before it
  asks lumap, so a slip in length costs no try.
- **No old PIN is saved, so none is replaced and nobody is told.** The to-do's sentence about a saved
  6-digit PIN does not hold: neither PIN was ever written to a file. `phones.json` holds phones only; both
  PINs live in memory and end with lumap. A person is told nothing at the first start because nothing they had
  has gone.
- The way in that always works, "Scan the code on the computer instead.", stands after the wait on the
  **lock card** only. The two other PIN boxes (*This phone*, a window's controls) are for a phone that is
  already in by the code and wants a name; scanning it again gives none, so there it would be false.

**The odds now** (one typed PIN is tried against both):

| Guessing from | 10 minutes, role PIN | 10 minutes, both | 8 hours, session PIN | a day, session PIN |
|---|---|---|---|---|
| one address | 1 in 4 million | 1 in 2 million | 1 in 187 000 | 1 in 62 000 |
| 254 addresses | 1 in 62 000 | 1 in 12 600 | 1 in 740 | 1 in 250 |

The last two columns are why there is a new to-do, `session-pin-works-only-after-it-is-shown`: that PIN is
taken for as long as the remote runs, so length alone does not close it. The figures for 10 minutes come from the
second reading's counts; the others from 25 tries in 7.5 minutes, then 15 minutes of silence.

## Files changed

- `crates/lumap-control/src/web/auth.rs` (`fresh_pin`, `pin_in_groups`, `typed_pin`), `phones.rs`,
  `phones/pin_guard.rs` (words), `mod.rs` (words)
- `crates/lumap-session/src/state/control.rs`, `phones.rs` (words)
- `crates/lumap-app/src/editor/panels/steps/controllers.rs` (`big_pin`)
- The phone page: `assets/remote.html`, `remote-link.js`, `remote-room-walk.js`, `remote-window.js`
- Tests: `web/pin_wait_tests.rs`, `web/phones/tests.rs`, `controllers.rs`; `tests/remote/link`, `answers`,
  `remote` and `window.test.mjs`
- `docs/interactive/phone-remote.md`, `docs/reference/troubleshooting.md`, `CHANGELOG.md`, the to-dos

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-control --all-features -E 'test(/pin|phones|sync_tests|pairing/)'`, new:

- `both_pins_are_eight_digits_also_after_a_change`: before, 6 digits.
- `a_pin_is_taken_with_or_without_its_space_and_never_with_six_digits`: before, its first six digits were
  the whole PIN and got in, and one with a space was refused.
- `a_pin_does_not_outlive_lumap_so_an_old_short_one_is_never_taken`: a guard. It passes before the change
  too, since no PIN was ever saved.
- `role_scoped_pin_is_single_use_and_expires_after_10_minutes` (changed): it said 6.

`cargo nextest run -p lumap-app --all-features -E 'test(/known_phones_card/)'`: the PIN's label is now in two
parts, the second "1234 5678" and more than 30 points high.

`node --test tests/remote/*.mjs`, run: 229 pass. With the old page files 3 of them fail: the new `the PIN is 8
digits, with or without its space, and a phone made to wait is told the other way in`, and two whose
6-digit PINs were changed to 8. `window.test.mjs` had its PINs changed too.

Then clippy for the three crates with `-D warnings`, and `cargo xtask docs`: the generated `site/docs`
pages need regenerating.

## To check by hand in the app

- **Make 10-minute PIN**: the PIN is large, in two groups, and the card still fits a narrow panel.
- Full remote, **Hold to show PIN**: the same, and the button stays under the pointer.
- On a phone: the number keypad comes up; type 8 digits; paste "1234 5678".

## To check on the real rig

- Read the PIN from the sofa.

## Least sure of

- **Every way left for a program to become a remembered phone with no person** is listed in
  `only-a-person-lets-a-phone-in.md`. This change makes guessing a role PIN 100 times harder. Several unused
  role PINs at once still multiply the odds, each one by one more.
- The session PIN over hours, above. What it gives is the bare token, which is no person, but it is the
  Full role over the room.
- The phone's field hides what is typed (as before), so it does not show the digits in groups of four.
- A phone page still open from before the update takes 6 characters until it is loaded again.
- If the system had no randomness and its clock stood still, `pair_pin` would look for a new PIN until the
  clock moves. The system has randomness on every platform lumap runs on.

Lines most likely not to compile or pass: `h.get_by_label("1234 5678").rect()` in `controllers.rs`;
`big_pin` in the closure of `horizontal_wrapped`; `let shown = auth::pin_in_groups;` in the test.

## Left on the to-do

Nothing. The countdown on the phone is still the page writer's (`role-pin-lockout-is-shared-by-everyone`): it
must keep the scan line this change adds.

## Second reading 2026-12-22

By an agent that did not write it. No Rust was compiled or run; the page tests were, 229 pass. Verdict: ready for the
lane.

**Who gets what:** the chain of trust is the table in `only-a-person-lets-a-phone-in.md`, same heading. The session's PIN
gives the bare Full token and no phone id; a PIN made for a role gives a remembered phone.

**The maker.** `fresh_pin` takes 64 bits from `getrandom` and the remainder by 100 million: the skew is one part in 10^11.
`{:08}` keeps leading zeros, and PINs stay text on both sides, so "00012345" is shown "0001 2345" and taken. Compared
in constant time.

**What is typed.** Spaces go, on the phone and in lumap. A dash, letters, full-width digits, or six digits are refused on
the phone with "Type the 8 digits the computer shows.", which costs no try; sent straight to `/api/pair` they are a
wrong PIN of any length and are counted. Nothing there can panic: `typed_pin` cuts no text, and `pin_in_groups` uses
`get`. There are two routes in, one function each (`redeem_pin`, `pair_pin`), and lumap itself has no PIN field.
A wrong PIN is told apart from nothing.

**The odds.** The table above is right; a simulation of both guards gives the same. From 254 addresses the most tries are:

| | 10 minutes | 8 hours | a day |
|---|---|---|---|
| Session PIN | 6350, 1 in 15 700 | 138 000, 1 in 720 | 406 000, 1 in 246 |
| Role PIN | about 1600, 1 in 62 000 | it ends after 10 minutes | about 87 000 if there were always one, 1 in 1150 |

Changing the session PIN after ten wrong tries changes none of it: each try is 1 in 100 million whichever PIN stands. The
change stops nobody, and the guide's "Ten failures across phones change the PIN" is true but no protection. What the
plan leaves out: the session's figures hold up to 1024 addresses. Past that `pair_pin` forgets the oldest, and
there is no limit (written in `session-pin-works-only-after-it-is-shown`, now priority 1). The cure is that to-do and not
a line here: it changes what the owner sees and needs a clock in its tests.

**Fixed.** "Scan the code on the computer instead." was half true. The code in lumap is the Guest one until *Full remote*
is chosen, and even the Full one gives no name. The lock card now says "Or choose Full remote in lumap and scan its
code: that lets this phone in now, without a name."; the two guide pages say the same.

**New to-do:** `the-pin-box-can-show-its-digits`; two of the three boxes hide eight digits with no way to look.

**The tests** go through the real routes. The first two and the changed one fail without the change;
`a_pin_does_not_outlive_lumap_...` is a guard, as the writer says.

**For the lane.** The commands above, this order. Most likely to fail: `h.get_by_label("1234 5678").rect()`; the height of
the PIN in a picture test of the *Phone remote* card; the generated `site/docs` pages, which need `cargo xtask docs`.

## Last reading 2026-12-22

**READY for the lane**, together with `only-a-person-lets-a-phone-in` and the approvals branch (the lead: never alone;
the merge list is in that plan). No Rust was compiled or run; the page tests: 229 pass. Eight digits are better than
six in every case below.

**The odds, worked out again from the constants.** Session PIN (`pair_pin`): 5 tries, then waits of 30, 60, 120, 240 and
480 seconds; forgotten after 15 minutes without a try. The best a guesser can do is 25 tries every 22.5 minutes from
each address. Role PIN (`pin_guard.rs`): the same waits for each address and link, and past 30 wrong a minute from
everybody but the Full link each try costs a wait.

| Tries, and the chance | 1 address | 254 addresses | 1024 addresses |
|---|---|---|---|
| Session PIN, 10 minutes | 25, 1 in 4 million | 6350, 1 in 15 700 | 25 600, 1 in 3900 |
| Session PIN, 8 hours | 545, 1 in 183 000 | 138 000, 1 in 720 | 558 000, 1 in 180 |
| Session PIN, a day | 1600, 1 in 62 500 | 406 000, 1 in 246 | 1.6 million, 1 in 61 |
| Role PIN, its 10 minutes, no link | 25, 1 in 4 million | 1600, 1 in 62 000 | 5450, 1 in 18 000 |
| Role PIN, its 10 minutes, with the bare Full token | 50, 1 in 2 million | 7950, 1 in 12 600 | 31 000, 1 in 3200 |

The last row was not in the plan, and it is the program D12 is about.

**Above 1024 addresses** the two differ. The role PIN's guard makes a new address wait, so the last column is its worst.
`pair_pin` lets the oldest address go, so with 1025 or more there is **no limit but speed**: at 1000 tries a second an
even chance after 19 hours; at 100 a second, 1 in 12 in a day (speeds assumed, not measured).

**IPv6.** lumap does not listen on it: the plain and the https door both bind `0.0.0.0` (`Gate::listen` in `intake.rs`,
`tls/mod.rs`), so no machine on the network has a /64 to use. Both guards count the whole address, not its /64: should
lumap ever listen on IPv6, one machine would be without limit at once.

**One machine can have more than 1024 addresses today**, though not by IPv6:
- **A program on this computer.** The door takes connections from the computer itself, and there any address in
  127.0.0.0/8 can be the sender's (tried on Linux with a plain socket; Windows has the same range; a Mac by default only
  127.0.0.1). On every system it can also connect to the https relay's own door on 127.0.0.1 and write any address
  it likes in the 21 bytes before its request: `accept_tls_relay` asks for no secret, only the letters `LMP1`.
- **A machine on a network larger than 1024 addresses**, which can take one free address after another. On a home's 254
  it can take most of them: the middle column.
What it wins is the bare Full token, no name. Written in the first line of `session-pin-works-only-after-it-is-shown`.

**The new words.** Every label is the code's own: *Full remote* (`RemoteRole::label`), *Hold to show PIN*, *Make 10-minute
PIN*, *Allow*, *More* and *This phone* (under the *Room* tab). The lock card and both guide pages say what is true: the
Full code lets a phone in with no name, *Make 10-minute PIN* gives it one. The lock card does not say that such a phone
cannot record or say yes; `the-first-phone-is-told-how-to-get-a-name` puts that beside the code.

**Changed** (words only): the count in the note at the top of `pin_guard.rs`.

**Read as a compiler:** nothing found. `rustfmt --check` passes on each file. `sync_tests.rs` and `web/tests.rs` still
try "000000" as a wrong PIN, which is wrong for any PIN now, so they pass.
