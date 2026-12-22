# only-a-person-lets-a-phone-in: a link's token can no longer press Allow for a waiting phone

**THE DANGEROUS KIND (tokens, phone links).** Written by reading; **no Rust line here has been
compiled or run**. A second reader reads it before it is built.

This is also the fix for what another branch calls `a-link-cannot-let-its-own-phone-in`: one fault,
found twice.

The claim, checked in the code, is **true**: `/api/phones/allow` asked only for the Full role. A program
with the full link's bare token could open a Full or Show invitation without showing the token, press
Allow for itself, and be a remembered phone, which passes for a person everywhere D12 is kept.

**The rule** (`may_let_in` in `phones/http.rs`): Allow is taken from a phone lumap remembers, with the
Full remote, that is still remembered at that moment; or in lumap's window, from a person (the lab's
click and a phone's pointer are refused there now, as at every other yes). Nothing else.

**The chain.** A remembered Full phone comes from Allow at the computer, from a PIN for the Full remote
made there, or from Allow on a phone that came that way. So every chain begins with a person at the
computer, and no time limit between links of it is needed. Two programs that each hold the token cannot
start one: neither can allow, itself or the other. **The Full QR code and the PIN beside it do not start
one either**: they give the bare token, not a name (the task thought they did). Such a phone needs Allow at
the computer, or a *Make 10-minute PIN*, before it can let others in.
A waiting phone cannot allow itself: it has no key until it is let in, and what it polls with is not one.

**Every other route that changes what a phone may do:**

| Route | Who may, by what proof |
|---|---|
| `POST /api/phones/invite/redeem` | anybody with the invitation's code; Room, Guest and Game get in at once, Full and Show wait |
| `POST /api/phones/pending` | the waiting phone, by its own claim secret |
| `GET`, `POST /api/phones/me` (name) | the remembered phone itself, by its own key; it names only itself |
| `POST /api/pair` | anybody with a right PIN: one made for a role gives a name, the one beside the QR code gives the bare Full token; a link's token gives its own role back |
| `GET /?token=` | anybody with a link: that link's role, no name |
| `GET /api/phones` (list) | the Full role, a bare token too; it shows names, ids and the waiting phones' two digits, no key |
| `POST /api/phones/deny`, `/remove`, `/party-over` | the Full role, a bare token too, as before |
| change a phone's role | no route; a phone gets another by a new invitation or PIN |
| make or close an invitation, make or show a PIN, rename from the computer | no route; only in lumap's window, where the lab or a phone's pointer can still click them (to-do below) |

Found on the way, not done: a bare token can remove the owner's own phone, again and again (to-do
`a-program-cannot-remove-the-owners-phone`); the lab can make and read a PIN (to-do
`the-lab-cannot-make-a-phone-a-pin`).

## Files changed

- `crates/lumap-control/src/web/phones/http.rs`: `may_let_in`, the 403 with its reason.
- `crates/lumap-app/src/editor/panels/steps/controllers.rs`: the guard at *Allow*. Its test:
  `known_phones_tests.rs` (new), as `controllers.rs` is near 1000 lines.
- `crates/lumap-control/src/web/let_in_tests.rs` (new); `phones_owner_tests.rs`: one `mod`, and one step
  changed.
- `docs/interactive/phone-remote.md`, `CHANGELOG.md`, the to-do and two new ones.

No file of the phone page: it has no Allow button.

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-control --all-features -E 'test(/let_in|phones/)'`, over the real socket:

- `a_program_with_the_full_links_token_lets_nobody_in_not_even_itself`: the token shown four ways, and the
  cookie of the PIN beside the QR code; two programs, for themselves and for each other. Before: 200.
- `a_phone_removed_while_its_request_was_on_its_way_lets_nobody_in`: before: 200.
- `the_computer_or_a_known_full_phone_lets_a_phone_in`: a guard. It passes before the change too, and fails
  if the rule refuses too much. Also that a known Show, Room or Guest phone lets in nobody.
- `only_the_owner_may_manage_known_phones_over_the_real_socket` (changed): its Allow step pinned the fault,
  a bare token let a phone in. It now expects 403 and the phone still waiting.

`cargo nextest run -p lumap-app --all-features -E 'test(/lets_no_phone_in|known_phones_card/)'`:

- `a_phone_that_has_the_pointer_lets_no_phone_in`: before, the click let it in. Deny still works.

Then clippy for both crates with `-D warnings`, and `cargo xtask docs`: the generated `site/docs` pages
need regenerating.

## To check by hand in the app

- Make a Full invite link, open it on a phone, press **Allow** at the computer: it is in, as before.

## To check on the real rig

Nothing of its own.

## Least sure of

Every way left, that I can think of, for a program to become a remembered phone with no person:

- **An open Room, Guest or Game invitation.** Whoever has its code is let in at once and remembered, and a
  remembered Room phone passes for a person. The code is in the link the owner sent.
- **The lab**: makes a PIN or a link in lumap's window and reads it (to-do above).
- **A phone's pointer or keyboard**, when the owner has switched it on: it can press the same two buttons, but
  the token alone shows it no picture of the screen to read them from.
- **Guessing a PIN** made for a role: `pairing-pins-of-eight-digits`, the next commit.
- **A copied key**: a program that reads a remembered phone's cookie is that phone. lumap cannot tell.
- **Writing `phones.json`** on this computer. Whoever can has the computer already.
- **A person fooled**: a program opens the invitation just when a person expects their own phone, and they
  press Allow without comparing the two digits. A bare token can also deny the real one first.
- **A remembered Full phone** lets others in with no word on the computer but the longer list.

Lines most likely not to compile or pass: the match guard before the same pattern in `handle_phones_admin`;
in the app's test, `Harness::builder().build_ui_state` with a closure that owns `applied`, and that a phone's
hands stay "on" with nothing ticking them down.

## Left on the to-do

Nothing.
