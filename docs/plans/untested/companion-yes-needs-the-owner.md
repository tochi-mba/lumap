# companion-yes-needs-the-owner: a friend's phone cannot say yes to the companion

**THE DANGEROUS KIND (who may approve what a program asks for).** Written by reading; **no Rust line
here has been compiled or run**. The page tests were run (`node --test tests/remote/*.mjs`, 228 pass).
It must not land until the commands below pass and somebody who did not write it has read it.

`companion_asker_for` made a remembered phone the same asker for the Full and the Room link. The Room
one is now an asker of its own, `CompanionAsker::RoomPhone`. `may_say_yes` did not change: it lists who
may, so a new asker is refused by default at every place that asks it.

- **Yes** counts from: the person at the computer, a phone that joined with the Full link, and a voice
  (left alone, see `spoken-yes-answers-only-a-spoken-ask`).
- **No** counts from those and from a phone that joined with the Room link.
- A Guest link's phone, and any link's token with no remembered phone, can say neither, as before.
- A friend's yes is refused in words to the phone that sent it. The companion does not say it aloud, and
  nothing shows on the computer: it harmed nothing.

## Files changed

- `crates/lumap-core/src/companion/rights.rs`: `RoomPhone`, `may_say_no`, `YES_IS_THE_OWNERS`.
- `crates/lumap-core/src/command/mod.rs`: its label; it may ask for what a phone could.
- `crates/lumap-control/src/web/roles.rs` (two lines; another writer's file): who it is.
- `crates/lumap-control/src/web/trackpad_keyboard.rs`, `batch7_routes.rs`: the 403 for a typed or pasted
  yes says which of the two reasons it is; the words for a program now name the Full remote.
- `crates/lumap-session/src/state/companion_rights.rs`, `control_batch7.rs`: the refusal, and its no.
- `crates/lumap-session/src/state/notify.rs` (one line; another writer's file): its notices are a phone's.
- `crates/lumap-control/assets/remote.html` (one line), `remote-companion.js` (another writer's files): on
  the Room link the question has **No, leave it** and a line instead of the Yes.
- `docs/interactive/phone-remote.md`, `docs/interactive/companion.md`, `docs/developers/companion.md`,
  `docs/adr/0007-companion-rights-and-undo-tonight.md`, `CHANGELOG.md`.

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-session -E 'test(/keyboard_companion_tests/) + test(/companion_rights_tests/) + test(/copilot_card_tests/)'`

- `a_friends_phone_cannot_say_yes_and_can_say_no` (new), over the real socket, for the keyboard, the
  clipboard and the companion's own box: a phone that joined with a Room invitation is refused, its no
  counts, a bare token's no does not, and a phone allowed in with a Full invitation says yes. Without the
  change the first yes runs.
- `a_phone_that_joined_may_still_type_or_paste_a_yes`: **changed**. It joined with a Room invitation and
  expected the yes to count, which is the fault. It now joins with a Full one.
- `a_paired_room_phone_on_the_real_route_is_a_phone_and_may_say_yes`: **changed and renamed** to
  `a_paired_room_phone_on_the_real_route_is_a_room_phone_and_may_only_say_no`. It pinned the same fault.
- `a_yes_from_a_page_answers_only_the_question_that_was_on_it`: **changed**: its phone is now on the Full
  link, because it says yes and replaces a waiting question. What it checks is the same.
- `a_bare_or_unattributed_card_answer_is_never_taken`: one more asker that may not.

`cargo nextest run -p lumap-core -E 'test(only_people_in_charge_of_the_room_may_say_yes)'` and
`cargo nextest run -p lumap-control -E 'test(/roles/)'` (the table of who is who: Room changed).

`node --test tests/remote/answers.test.mjs`: `a friend's phone, on the Room link, gets No and no Yes, and
reads who may say yes` (run: passes, and fails on the page as it was).

Then `cargo nextest run --workspace`, clippy with `-D warnings`, and `cargo xtask docs` (the `site/docs`
pages are stale until then).

## To check by hand in the app

- A phone joined with a Room invitation, one with a Full one, the companion waiting: the first has No and
  the line, the second Yes and No.
- The first types *yes* in **Talk to Companion**: the phone says why not, and the wall says nothing.

## To check on the real rig

Nothing of its own.

## Least sure of

- **The attack that is left**: a program that gets a phone in on the Full link. A Full invitation needs
  **Allow** at the computer; a ten-minute Full PIN does not, so whoever reads that PIN is the owner.
- **What an owner loses**: an owner whose own phone joined with the Room link can no longer say yes on it.
  The line on the page says to join with the Full link. Nothing changes the link of a remembered phone
  by itself.
- **What a friend loses**, which nobody asked for in so many words: while a question waits, a Room phone
  cannot replace it with one of its own and hears "ask again after that". Who may replace has always
  followed who may answer, and otherwise a friend could swap the question under the owner's spoken yes.
- **What a friend can do**: say no to a question the owner wanted. The owner asks again.
- A yes sent when no question waits is an ordinary message in the companion's box, and is refused at the
  keyboard's and clipboard's door, as a program's already was.
- `rights.rs` gives the asker a new name in JSON, `room_phone`. I found nothing that reads those names
  from a file or a client, by searching.

## Left on the to-do

- A yes said aloud by anybody in the room: `spoken-yes-answers-only-a-spoken-ask`, not touched.
- What a guest's phone sees of the companion's answers: `guest-phone-sees-companion-answers`.

## Second reading 2026-12-22

By somebody who did not write it. Read, not compiled or run; `node --test tests/remote/*.mjs`: 228 pass, 0 fail.

**The three changed tests** are what the rulings ask: two of them joined, or posted, with the Room link and
expected its yes to count; the third needs a phone that may say yes and replace a question, so it moved to
the Full link, and what it checks is the same.

**Who the owner's phone is**: the request's own token (cookie, `Authorization` or `X-Lumap-Token`) is that of
a remembered phone (`PhoneStore::verify_token`) whose stored role is Full. The link's token, and the pairing
PIN behind **Hold to show PIN**, give the Full role with no remembered phone, so neither says yes.

**Fixed, older than this change**: `POST /api/phones/allow` took the bare Full link. A program that holds it could
let in a phone that waits, its own request for a Full invitation included, and then say yes as the owner. It now
needs a remembered phone (403 in words otherwise). `only_the_owner_may_manage_known_phones_over_the_real_socket`
**changed**: it expected the bare link's Allow to work; now it is refused, and the owner's own phone may. Deny and
Remove still take the link: they give nothing.

**Can a Room phone read the Full PIN or QR?** Nothing serves the editor's window. `/api/companion/view.png` is the
wall with shared screens redacted; as the live camera, once the owner allowed that, it is the room, so a
computer screen that the camera sees is in it. **Hold to show PIN** is short, but a ten-minute PIN and the QR
stay on the screen. Not changed.

**A friend's no**: it ends the question that waits, also when it names none (`/api/keyboard`). It leaves nothing
behind, so a new ask can be approved. But a program that joined by an open Room invitation could say no to each
one as it comes; what stops it is **Remove** beside that phone, or answering first. A decision for the lead, not a
fault of this change. That a Room phone cannot replace a waiting question is right: it could swap it under
the owner's yes.

For the lane, first: `cargo clippy -p lumap-core -p lumap-control -p lumap-session --all-targets -- -D warnings`, then
`cargo nextest run -p lumap-control -E 'test(/phones/) + test(/roles/)'` and the commands above.
Most likely to fail to compile: `joined` in `keyboard_companion_tests.rs` (its imports and patterns);
`why_its_yes_is_none` as a `const fn`; the guard arm in `phones/http.rs`.

## Last reading 2026-12-22

**READY for the lane.** Read, not compiled or run. This branch also holds
`remote-keyboard-cannot-press-yes-in-lumap`, which is at STOP: see its last reading.

**Who may let a phone in** (`POST /api/phones/allow`, `phones/http.rs`): the Full role is asked first, then a
remembered phone. Both come from the same token (`resolve_caller_at` takes the first that is good), so a
remembered Room, Show or Guest phone is refused, also beside the bare Full token. A phone that waits has no token
of its own, so it cannot allow itself. **Allow** at the computer does not use this route
(`approve_pending_from_computer`). The changed test expects what the ruling says; it does not try a remembered
Room or Show phone, only a remembered Guest one (the other branch's `let_in_tests.rs` tries all three).

**Still open to the bare Full link**: `GET /api/phones`, and `POST` to `deny`, `remove` and `party-over`. Noted on
`remote-hands-open-no-other-door`. No route makes an invitation or a PIN, shows one, or changes a role.

**To reconcile when `only-a-person-lets-a-phone-in` (ec0ce5d5) meets this branch.** Both close the same route.
Take its rule, which also refuses a phone removed while its request was on its way:
- `phones/http.rs`: its arm `if !may_let_in(store, caller)` in place of `if caller.is_none()` here, and one
  sentence of the two (`ONLY_A_PERSON_LETS_IN` there, `A_LINK_LETS_NOBODY_IN` here). Both add the same `caller`
  argument to `handle_phones_admin`. With both arms kept, a bare link would get whichever comes first.
- `phones_owner_tests.rs`, `only_the_owner_may_manage_known_phones_over_the_real_socket`: the lines after "The
  owner's link does each of them but Allow"; the words this branch expects are "may be a program".
- `docs/interactive/phone-remote.md` and `CHANGELOG.md`: one sentence each.

**Changed** (no behaviour): the first line of `phones_owner_tests.rs` said the link may allow; it is now
the line the other branch has.
