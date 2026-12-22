# keyboard-to-the-companion-says-who-typed: a program cannot approve its own ask through the couch keyboard

**THE DANGEROUS KIND (tokens, phone links, the companion's doors).** Written by reading; **no Rust
line here has been compiled or run**. It must not land until the commands below pass and a second
agent, who did not write it, has read it. It stands on `remote-links-that-do-not-bite`, which has
not landed either.

The claim, checked line by line, is **true**: `authorize_keyboard_or_clipboard` let any Full or Room
token in, the session named whoever typed to the companion `CompanionAsker::Phone` with no phone,
and `may_say_yes` accepts `Phone`. `/api/clipboard` runs the same code.

The cure uses what `/api/companion/tell` already has: `RemoteRole::asked` wraps the words in
`RemoteCommand::Asked` with who sent them. Only a remembered phone (it carries its own phone token)
is `Phone`; a link's token is `OutsideAi`, which `may_say_yes` refuses. `rights.rs` is not touched.

## Files changed

- `crates/lumap-control/src/web/trackpad_keyboard.rs`: which words go to the companion; the refusal.
- `crates/lumap-control/src/web/roles.rs`: `asked` names who typed or pasted them.
- `crates/lumap-control/src/web/batch7_routes.rs`: a "yes" it may not say is answered 403 in words.
- `crates/lumap-session/src/state/companion_rights.rs`, `control_batch7.rs`: the session runs them
  as whoever was named; words nobody is named for are an outside AI's; it refuses the yes itself too.
- `crates/lumap-core/src/companion/turn.rs`: `says_yes` and `says_no`, moved from the session so the
  web can use the same list.
- `docs/developers/companion.md`, `docs/interactive/phone-remote.md`, `CHANGELOG.md`.

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-session -E 'test(/keyboard_companion_tests/)'`, over the real socket:

- `a_program_with_a_token_cannot_type_or_paste_a_yes_to_its_own_ask`: both doors, Full and Room,
  three ways to show the token. Without the change: 200, and the keep-out places are gone.
- `a_phone_that_joined_may_still_type_or_paste_a_yes`: both doors. It guards the cure (it passes
  before the change too): it fails if every yes is refused.
- `a_program_may_still_talk_to_the_companion_and_is_named_as_one`: without the change the asker is
  `Phone`.
- `a_yes_nobody_is_named_for_approves_nothing_in_the_session_either`: without the change it runs.

`cargo nextest run -p lumap-core -E 'test(a_yes_and_a_no_are_whole_answers)'`

Then, because `asked` and `says_yes` are used by every companion road:
`cargo nextest run -p lumap-control -p lumap-session --all-features`, and clippy with `-D warnings`.
`cargo xtask docs` (the `site/docs` pages are stale until then).

## To check by hand in the app

- A phone opened by the QR code of the Room link: type *yes* to **Companion** in the keyboard drawer
  while the companion waits for one. The drawer says why not, and the card still shows the question.
- The same on a phone that joined with an invitation: it is done.

## To check on the real rig

Nothing of its own.

## Least sure of

- `roles.rs`, `RemoteCommand::TrackpadKeyboard(ref typed) if ...` followed by `Box::new(command)`,
  and `companion_rights.rs`, `match typed.text_for_the_companion()` whose `None` arm moves `typed`:
  both lean on the borrow ending in time.
- "Joined" means remembered (an invitation or a phone's own PIN). A phone that only scanned a QR
  code, or used the session PIN, is not told apart from a program, here as on `/api/companion/tell`.
- A program that itself redeems an open Room invitation is a remembered phone and may say yes.
  Nothing in a request tells it from a person's phone.
- Words typed to the companion no longer count as a person's touch in `note_phone`
  (`ambient_night.rs`), as a message on `/api/companion/tell` never did.

## Left on the to-do

Nothing of the claim. The to-do's own file belongs to the fourth crew.
