# sketch-and-votes-end-with-the-party: what a guest sent before Party's over is refused in words, not called done

Written by reading; **no Rust line here has been compiled or run**. It touches what a guest's link may
do, so a second agent must read it.

The to-do's first sentence is **out of date**: the stroke and the vote were cured before this base.
Checked in the code: every command of a Guest or Game link is stamped with its party (`stamp_party`),
and `Editor::run_of_party` alone decides, before anything looks at the command. One from an ended party
is never applied, kept stroke or vote; one handled before the end was applied before it. The open vote
ends uncounted. `player_seats_party_tests.rs` proves it over the real socket.

What was still wrong: a refused command came back as `Ok(false)`, so a tap that carries an action id was
answered `done, ok: true` for something that was not done. It is now refused with "The party is over, so
this was not done."

## Files changed

- `crates/lumap-session/src/state/player_seats.rs`: `run_of_party` answers with the reason (the file is
  at its 1000 lines; the count did not change).
- `crates/lumap-session/src/state/player_seats_party_tests.rs`: the test.
- `CHANGELOG.md`; the to-do's title and files now name what is left.

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-session -E 'test(/player_seats::party_tests/)'`

- `a_stroke_or_a_vote_from_before_partys_over_is_refused_in_words_not_called_done`: both routes and the
  event stream, over the real socket. Without the change the stream says `"ok": true`.

## To check by hand in the app

Nothing new to see on an ordinary guest's phone: its page closes at Party's over, as before.

## To check on the real rig

Nothing of its own.

## Least sure of

- Who hears the reason. A plain `POST` was answered 200 before lumap looked, and an old page's stream
  ends at Party's over ("bye"), usually before the reason could reach it. The reason reaches a page still
  open on the new link with the old count. After the end, the old link gets 401.
- The test reads the event stream by hand and waits at most 5 seconds for it.

## Left on the to-do

The four small things that are not about the party (holds of dropped rules, follower pins in saved
atmospheres, cue triggers matched by name in `validate()`, the lock round `ConsentBook::load_saying`).

## Second reading 2026-12-22

By an agent that did not write it; nothing compiled or run. Nothing to fix.

- `Tracked` is wrapped round `OfParty` (the stamp is put on first), so the refusal does reach `reply.finish`. No caller
  or test relied on `Ok(false)`; `poll_remote` counts only `Ok(true)`, so nothing else changes.
- The new test fails without the change (`ok` is true). It reads whole events: each is sent as one chunk.
- For the lane: `cargo nextest run -p lumap-session -E 'test(/player_seats::party_tests/)'`. Most likely to fail: the
  202 for the vote, and the 5 seconds for the `state` event, both in the new test.
