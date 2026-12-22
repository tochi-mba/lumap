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
