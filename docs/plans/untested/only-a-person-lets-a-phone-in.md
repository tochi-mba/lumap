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

**For whoever merges 682618a1 and a61bfdd1:** the one list is under "Merging with the approvals branch" below.

**The tests.** `a_program_...`, `a_phone_removed_...`, `a_phone_that_has_the_pointer_...` and the changed step fail without
the change; `the_computer_or_a_known_full_phone_...` is a guard, as the writer says. New:
`only_a_known_full_phone_reads_the_two_digits_a_person_compares`, which fails without this reading's fix. All but
`a_phone_removed_...` (which must catch a race, so it calls the handler) go through the real socket or the real card.

**For the lane.** First `cargo nextest run -p lumap-control --all-features -E 'test(/let_in|phones/)'`, then
`cargo nextest run -p lumap-app --all-features -E 'test(/lets_no_phone_in|known_phones_card/)'`. Most likely to fail:
the closure that moves `applied` in `known_phones_tests.rs`; the row of the *Known phones* card, whose sentence is
longer now, in any picture test of it.
`controllers.rs` has 964 lines.

## Merging with the approvals branch

One list, made from this plan's notes and those in `companion-yes-needs-the-owner.md` and
`remote-keyboard-cannot-press-yes-in-lumap.md` there; it replaces all of them. Their tip is 44163f45 (a7ffe8e7,
5212f74d, a61bfdd1, 682618a1). **The lead: this change, the PINs and that branch land together, never alone.**
`git merge-tree --write-tree` of 5b778f57 and 44163f45 reports two files in conflict, two places in each. What Git
merges by itself is wrong in six more rows, marked **by hand**.

| File | What to do |
|---|---|
| `web/phones/http.rs` (conflict, 2) | Keep this branch's side of both. Drop theirs: the constant `A_LINK_LETS_NOBODY_IN` with its doc line, and the arm `("POST", "/api/phones/allow") if caller.is_none()` with its comment. The `caller` argument both add comes out once. |
| `web/phones_owner_tests.rs` (conflict, 2) | Keep this branch's side of both. Drop theirs from `assert!(text.contains("may be a program")` to `assert!(store.list_pending(unix_secs()).is_empty());`: the words are gone, its `redeem_pin` has no `PinFrom` and would not compile, and `let_in_tests.rs` tests a known phone's Allow. |
| `panels/steps/controllers.rs` (**by hand**, one line) | At *Allow*, `crate::editor::web_page_ui::refuse_all_but_a_person(ui.ctx())` becomes `refuse_all_but_a_person(ui.ctx())`: their `use` line imports it, and the workspace has `unused_qualifications` on, which `-D warnings` makes an error. The rest is right as Git makes it, read in the merged tree: the greyed *Allow* and `refuse_all_but_a_person` on its click (the lab), the guards on *Make 10-minute PIN* and both switches, and `if held && !refuse_all_but_a_person(..)` round the `big_pin` line. 980 lines. |
| `panels/steps/known_phones_tests.rs` (**by hand**) | `a_phone_that_has_the_pointer_lets_no_phone_in`: a greyed button never sets the status line. Replace the `assert_eq!` on `h.state().status` with `assert!(h.query_all_by_label(PHONE_HANDS).count() > 0)` (short, for the same lint, as `use super::*` brings it; the words can be there twice, under the rows and at the pointer). It then no longer proves the guard on the click; nothing tests that with the lab. |
| `ui_tests/remote_hands_tests.rs` (**by hand**) | In `a_phone_gives_itself_and_others_nothing_more`, `" PIN: "` becomes `" PIN:"` in both places. The second would fail; the first would pass whatever the button did. |
| `state/notify/manners_tests.rs` (**by hand**; neither reader had seen it) | `joined_phone` joins by a **Room** invitation, and a Room phone is no person after the merge. Three tests fail: `a_link_may_still_say_friends_are_here_and_a_phone_that_joined_ends_it`, `while_friends_are_here_a_program_cannot_pass_its_words_off_as_typed`, `a_programs_typed_words_stay_off_the_wall_while_nobody_knows_whether_friends_are_here`. Give it a PIN for the Full remote instead (`issue_role_pin`, then `redeem_pin` with a `PinFrom`), and add that a Room phone's *off* is refused. |
| `web/types.rs`, `state/notify/manners.rs` (**by hand**) | Three texts, not two: `ERR_FRIENDS_FROM_A_LINK`, `ERR_WORDS_FROM_A_LINK` and `ERR_WORDS_FRIENDS_UNKNOWN` must say "with the Full remote", and "this link may be a program" is not true of a friend's phone. |
| `docs/ambient/notifications.md`, `docs/interactive/phone-remote.md` (**by hand**) | "a phone lumap knows by name" becomes "a phone lumap knows by name with the Full remote", for ending *Friends are here* and for typed words. |
| `CHANGELOG.md` (merges) | Drop the last sentence of their first line, "A program that holds the Full link can no longer let another phone in.": this branch's line says it. |
| `web/batch7_routes.rs`, `web/roles.rs`, `state/companion_rights.rs`, `ui_tests/web_page_tests.rs`, `assets/remote.html`, `tests/remote/answers.test.mjs` (merge) | Nothing. The page tests were run on the merged files: 230 pass. |

`remote-keyboard-cannot-press-yes-in-lumap` is at STOP in its own last reading (a click that Windows brings late). As
the set lands together, the lead has to lift that first.

## Last reading 2026-12-22

**READY for the lane**, as part of the set above. No Rust was compiled or run; `node --test tests/remote/*.mjs`: 229
pass.

**Who reads a waiting phone's two digits.** One function decides both, `may_let_in` in `phones/http.rs`: it is asked by
the list and by *Allow*, so the two cannot drift apart. Everybody else with the Full role gets each waiting phone with
`"code": ""`, so they still count them, and see their names and ids. The waiting phone gets its own digits in the
answer to its invitation and each time it asks, against its own claim secret, and never another's. The computer's card
reads the store itself and shows them all. No other route, log line or file has them.

**"Ask again until it drew the same."** The digits are drawn once for each request, from the system's randomness, and no
call draws them again for a request that stands. A bare token alone can make no request. With a Full or Show
invitation's code anybody can make new ones, 16 at once, but can no longer know which digits to wait for. **What is
left needs no reading**: it sees its own digits, so it can hold 15 requests with 15 different pairs under the real
phone's name, and with the bare token deny the real one: 15 in 100 that one matches. The card then shows 15 rows of
one name, and the real phone says it was not let in. Denying is what makes this work, so it closes with
`a-program-cannot-remove-the-owners-phone`. It does not stop this change: before it, the match was certain.

**The odds in the table above are for a guesser with no link.** One with the bare Full token, which is the program
D12 is about, is not slowed by the overall limit: 254 addresses get about 7950 tries at a Full PIN in its 10
minutes, 1 in 12 600, not 1 in 62 000. One address gets 50, 1 in 2 million. See the other plan.

**Changed** (words only): the guide said a phone with the Full remote can let one in; no page has the button, only the
route takes it. `pin_guard.rs` said nothing of the Full link's share of the guesses.

**Can wait**, on the to-do list:
- `ONLY_A_PERSON_LETS_IN` sends the reader to "a phone lumap remembers", which has no *Allow* to press. Only a program
  reads it.
- The empty *Known phones* card says "under More, This phone". The page hides that part from a *Show operator* or
  *Game pad* link (`more-phone`, `data-roles="full room guest"`), and *Make 10-minute PIN* makes a PIN for the remote
  chosen above, a guest's at first. Noted on `the-first-phone-is-told-how-to-get-a-name`.

**The new test** fails if the digits are not cleared (the program would read two digits, not ""), and if they are
cleared for everybody. Most likely not to compile: nothing found; first to look at are the closures in
`known_phones_tests.rs`.

**What still lets a bare token gain or keep a place:** none gains one by itself. It can guess a role PIN (above), and
take a place that an open Room, Guest or Game invitation's code gives anybody. It can deny and remove.
