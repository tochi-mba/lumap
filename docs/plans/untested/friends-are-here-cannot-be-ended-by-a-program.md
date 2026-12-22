# friends-are-here-cannot-be-ended-by-a-program: only a person ends Friends are here over a phone link

**THE DANGEROUS KIND (tokens, phone links).** Written by reading; **no Rust line here has been
compiled or run**. Only the page tests were run (`node --test`). It stands on
`keyboard-to-the-companion-says-who-typed` and must not land before it.

The claim, checked in the code, is **true**: `run_remote_command` took every `/ambient/friends` from
`/api/param` for a person's hand, and a notice with `written: true` for a person's words, whatever
token came with it. OSC, rules, MIDI and MCP were already held to "1 only" (`friends_control`).

The cure is the notion `e25cca93` uses, not a second one: `RemoteRole::companion_asker_for` (only a
remembered phone is `Phone`; a link's token is `OutsideAi`), `RemoteCommand::Asked`, `may_say_yes`.

## Files changed

- `crates/lumap-control/src/web/types.rs`: `needs_a_person`, `refused_to`, `friends_refusal` (the one
  rule, used by both layers) and the two refusals' words; `web/mod.rs` exports them.
- `crates/lumap-control/src/web/routes.rs`: the 403 with the reason, before anything is queued.
- `crates/lumap-control/src/web/roles.rs` (**held by the recording-doors writer**): one arm in `asked`.
- `crates/lumap-control/assets/remote.js` (**held by the phone-page writer**): two lines; a 403 now
  shows lumap's reason. It threw the reason away.
- `crates/lumap-session/src/state/control.rs`, `companion_rights.rs`, `notify/manners.rs`: the session
  refuses too, and a command nobody is named for counts as a program's.
- `crates/lumap-app/src/editor/panels/steps/ambient/notices.rs`: the switch's hint says who may end it.
- `docs/ambient/notifications.md`, `docs/interactive/phone-remote.md`, `CHANGELOG.md`.

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-session -E 'test(/notify::manners::tests/)'`, the first three over the real socket:

- `a_program_with_a_links_token_cannot_end_friends_are_here_and_is_told_why`: Full and Room, three ways
  to show the token, four values. Without the change: 200, and friends are gone.
- `while_friends_are_here_a_program_cannot_pass_its_words_off_as_typed`: without the change the words
  are on the wall. Also that a safety alert and a joined phone keep their words.
- `a_link_may_still_say_friends_are_here_and_a_phone_that_joined_ends_it`: a guard. It passes before
  the change too, and fails if the cure refuses too much.
- `anything_may_say_friends_are_here_and_only_a_person_that_they_left` (changed): its last step pinned
  the fault, a bare `Param` taken for a person. It now names the phone, and the bare one is refused.

`node --test tests/remote/room-mode.test.mjs`: `a phone lumap does not know is told why it cannot end
Friends are here`. Without the change the page says only "This link is not allowed to do that".

Then `cargo nextest run -p lumap-control -p lumap-session --all-features`, clippy with `-D warnings`,
and `cargo xtask docs` (the `site/docs` pages are stale until then).

## To check by hand in the app

- Open the phone page by the QR code, press **Friends are here**: it goes on. Press again: the phone says
  why not, the switch stays on, and nothing is said on the computer.
- The same on a phone that joined with an invitation: it goes off.

## To check on the real rig

Nothing of its own.

## Least sure of

- `roles.rs`: the guard reads `command` while it is being matched, and the arm then moves it.
- `Asked` round a `Param` or a `Notify` is new. Code that looks for a bare one from a remembered phone
  would miss it; none was found.
- A phone on the one-tap link, or let in by the PIN beside the QR code, cannot end it any more. That is
  D12 as the companion's yes already reads it; the to-do warned of it.
- The words a program marks as typed are not refused but cut to the name, so that a doorbell still
  shows. A sender that uses an action id is told why; a plain `POST` is still answered `{"ok":true}`,
  as for any notice whose words are kept off.
- A program that copied a remembered phone's own key, or redeemed an open Room invitation, is a phone.
- With *Let phones move the pointer* on, a program can click the switch in lumap's window: to-do
  `remote-keyboard-cannot-press-yes-in-lumap`.

## Left on the to-do

- *Keep personal on phone* still sends whole messages, codes included, to Full and Room links.
- A program holding a link counts as a phone for waking a room that started dark. This change leaves
  that door as it was; only a refused end of *Friends are here* wakes nothing.

## Second reading 2026-12-22

By an agent that did not write it. Nothing was compiled or run in Rust; `node --test tests/remote/*.mjs`: 228
pass.

**The changed test** (`anything_may_say_friends_are_here_and_only_a_person_that_they_left`): right. Its last step
sent a bare `Param` and called it "a person on the phone", but a bare token sends exactly that, so it
pinned what D12 forbids. The person is still tested, as the server names one (`Asked`, `Phone`), and
again over the socket. Nothing else in it was weakened.

**Every way to end it, and who asks:**

- The switch in lumap: the owner. The lab and a phone's pointer or keyboard are refused there
  (`refuse_all_but_a_person`), so the last doubt under "Least sure of" is out of date for this switch.
- `/api/param` with a remembered Full or Room phone: a person. With a bare token: refused, twice.
- OSC, MIDI, a rule, a cue, a webhook (through a rule), a shortcut, MCP and the bus (`SetParam`), the lab's
  `SetParam`, the Co-Pilot, the companion: all end in `friends_control`, on only.
- There is no command batch over HTTP that reaches it another way; `/ambient/friends` has one spelling, as
  `ParamAddress` refuses `//`, a last `/` and odd characters.
- By itself at 6:00, and by another lumap on this computer: as before.

**Every way round what it hides:** a notice whose topic is one of the owner's safety sources keeps its words,
whoever sends it (as before, and wanted); the list of sources and each app's pick can be widened only by a
person at the computer; *Keep personal on phone* (left on the to-do).

**Fixed:**

- While this computer's choices cannot be read, nobody knows whether friends are here, and every other
  program's words are kept off; a bare token's "typed" words still went up whole. They no longer do, and the
  sender is told. New test: `a_programs_typed_words_stay_off_the_wall_while_nobody_knows_whether_friends_are_here`.
- Friends turned on in another window were not looked for before typed words were let through.
- The doc of `RemoteRole::asked` named the new arm nowhere.

**Not decided here:**

- A bare token can still turn it on. As before, that hides words, never the names. What is worse: a phone on a plain
  link can no longer undo it. The computer can, with one press, and it ends at 6:00.
- A program with the full link's bare token can press **Allow** (`/api/phones/allow`), so with an open Full or Show
  invitation it can make itself a remembered phone: new to-do `only-a-person-lets-a-phone-in`.
- The plain `{"ok":true}` for words that were cut: it means "received", as for every notice, and lumap's own page sends an
  action id and is told. No person is misled.

**For the lane, first:** `cargo check -p lumap-session --tests`, then
`cargo nextest run -p lumap-session -E 'test(/notify::manners::tests/)'`. Most likely to fail to compile: the guard
and move in `RemoteRole::asked`; `why.filter(..)` in `words_from_a_phone` (it reads `self` just before `self` is
changed); `let [program, ..] = token_headers(..)` in the tests.
