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

## Second reading 2026-12-22

By an agent that did not write it. No Rust was compiled or run. Verdict: ready for the lane.

**The chain of trust.** From a fresh lumap with no remembered phone, every way to become remembered:

| Way | Roles | Who acts, by what proof | Can it start with no person at the computer? |
|---|---|---|---|
| *Allow* in lumap's window | Full, Show | a person's own click | closed: `controllers.rs`, `refuse_all_but_a_person` at *Allow* |
| `POST /api/phones/allow` | Full, Show | a remembered Full phone's own key | closed: `may_let_in` in `phones/http.rs` |
| A 10-minute PIN typed at `/api/pair` | any | whoever types it; it is made only in lumap's window | **open to the lab, or a phone's pointer or keyboard**: *Make 10-minute PIN* takes any click |
| Guessing that PIN | any | nobody | **open by luck**: at most 1 in 62 000 in its 10 minutes from 254 addresses |
| An open Room, Guest or Game invitation | that role | nobody after the link was made; its code is the proof | **open for Room, Guest and Game**; never Full or Show (`requires_approval`) |
| The session's PIN, or the QR code's link | none | - | closed: they give the bare token and no phone id |
| An MCP key, OSC, MIDI, the command bus | none | - | closed: none reaches the phone store |
| `phones.json` edited, a remembered phone's cookie copied | any | whoever has the computer or the phone | open, and not lumap's to close |

**Can something that began without a person become a remembered Full phone, or pass for a person?**

- With the bare Full token alone: no. It cannot allow, make an invitation or make a PIN.
- Through the lab or a phone's pointer: yes, by making a PIN or invitation. The lab reads it from the window. A
  phone's token alone shows it no picture of lumap's window, but `/api/companion/view.png` is the room camera's
  picture, and a PIN 32 points high on a laptop in view might be read there. Commit a61bfdd1 (another branch) closes
  making both.
- Through a **Room invitation**: not to Full, but it passes for a person here, because
  `companion_asker_for` gives a remembered Room phone `CompanionAsker::Phone`. What it gains over the bare Room
  token: ends *Friends are here*; sends words for the wall while friends are here; says yes or no to what the
  companion asked, by button and by typing. It does not gain recording (`/record/` is not in the Room's
  addresses), *Allow*, windows, the Co-Pilot's cards, or *Noted* (Full and Show links, on another branch, and
  open to a bare token there, so it is no person test). Commit 5212f74d (companion-yes-needs-the-owner) makes the
  Room phone a `RoomPhone` that `may_say_yes` refuses; `friends_refusal` asks the same function, so landing it
  closes all three. `ERR_FRIENDS_FROM_A_LINK` and `ERR_WORDS_FROM_A_LINK` must then say "with the Full remote":
  their advice, "open an invitation on it", would be false for a Room invitation.
- **By fooling the person at *Allow***: was open, and is fixed here. The bare token could read every waiting
  phone's two digits (`GET /api/phones`) and turn phones away. With the invitation's code as well, a program could
  ask again and again until it drew the real phone's digits, under the same name, and then deny the real one. The
  person compared the digits, and they matched. A caller that may not allow now gets the list without the digits.
  Denying is still open: `a-program-cannot-remove-the-owners-phone`, now priority 1.

**The guard.** The caller is found by the SHA-256 (or HMAC) of the key it shows, compared in constant time with every
phone's (`verify_token`). A forgotten phone fails there, and `is_revoked` asks again just before the approval; the
moment between those two locks is left, and is harmless. No route changes a role, so none can be lowered under it. A
waiting phone cannot allow itself: its record is made only inside `approve`, and its claim secret is hashed into the
waiting entry, never into `phones`. The role comes from the invitation; the request body has no field for one, so
nothing raises it. A request that shows both the bare token in `?token=` and a cookie counts as the bare token: it
refuses too much, never too little, and the page sends none.

**The owner's first phone.** The way in is not said where the QR code is. The one sentence that spoke of it was false
("No phones remembered yet. Scan the code or enter a PIN on a phone."): a scanned phone is never remembered. It now
names the way. The line under the code itself is a new to-do, `the-first-phone-is-told-how-to-get-a-name`,
priority 1. On the phone the refusals are right and complete. The live panel (`show_mode.rs`) shows the code but has
neither *Allow* nor *Make 10-minute PIN*.

**For whoever merges 682618a1 and a61bfdd1.** This guard is the fuller one: it also asks for the Full role by itself and
that the phone is still remembered. From 682618a1 drop, in `phones/http.rs`, the constant `A_LINK_LETS_NOBODY_IN`, the
arm `("POST", "/api/phones/allow") if caller.is_none()` with its comment, and the second `caller` parameter; in
`phones_owner_tests.rs` its whole hunk (its `redeem_pin` call lacks the `PinFrom` this base needs, so it would not
compile). Keep its CHANGELOG and plan words that are not about Allow. From a61bfdd1 keep every guard. In
`controllers.rs` put its `if held && !refuse_all_but_a_person(..)` round this branch's `big_pin` line, not round
`ui.monospace`, and keep the guard at *Allow*, which that branch lacks. In its `remote_hands_tests.rs`, change
`query_by_label_contains(" PIN: ")` to `" PIN:"`: the label now ends at the colon, so its last check would fail.

**The tests.** `a_program_...`, `a_phone_removed_...`, `a_phone_that_has_the_pointer_...` and the changed step fail without
the change; `the_computer_or_a_known_full_phone_...` is a guard, as the writer says. New:
`only_a_known_full_phone_reads_the_two_digits_a_person_compares`, which fails without this reading's fix. All but
`a_phone_removed_...` (which must catch a race, so it calls the handler) go through the real socket or the real card.

**For the lane.** First `cargo nextest run -p lumap-control --all-features -E 'test(/let_in|phones/)'`, then
`cargo nextest run -p lumap-app --all-features -E 'test(/lets_no_phone_in|known_phones_card/)'`. Most likely to fail:
the closure that moves `applied` in `known_phones_tests.rs`; the row of the *Known phones* card, whose sentence is
longer now, in any picture test of it; `handle_phones_admin` with seven arguments, which is clippy's limit and passes.
`controllers.rs` has 964 lines.
