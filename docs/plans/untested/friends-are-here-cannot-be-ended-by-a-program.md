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
