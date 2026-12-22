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
