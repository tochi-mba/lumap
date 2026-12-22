# guest-phone-sees-companion-answers: a guest's phone has a box for the companion, and says why not

**What a stranger's phone may do: read this before it lands.** The page half is written and its page
tests ran. The Rust in `wire.rs` was **not compiled**. The session half is not written (see "Left").

What the code said against the to-do:

- **Yes, do it** and **No, leave it** were already on the owner's phone, answering by question id,
  and only a remembered phone may say yes. Only the words afterwards were missing.
- A guest's page had **no box to ask the companion in** at all, though lumap has let a guest's link
  ask since the rights table. The to-do speaks of "the box they typed in", so the page now has one,
  while the companion is on. It gives no new right: `RemoteRole::permits` is not touched.
- A refusal needs no new field in the state. A tap's `done` event already goes to the one phone that
  sent it (`Hub::send_done`), so the words reach nobody else.

## Files changed

- `crates/lumap-control/src/web/wire.rs`: `guest_ask`, true for a guest's link while the companion
  is on, false for every other role. The companion's own state stays `null` for a guest.
- `crates/lumap-control/assets/remote.html`, `remote-home.js` (the box), `remote-companion.js` (the
  words after an answer), `remote.js`, `remote.css`
- `tests/remote/home.test.mjs`, `tests/remote/answers.test.mjs`
- `docs/interactive/phone-remote.md`, `docs/interactive/companion.md`, `docs/ordinary-names.txt`,
  `CHANGELOG.md`

## Tests written (name, and the exact command that runs them)

`node --test tests/remote/*.test.mjs` (ran 2026-12-22: `# tests 232`, `# pass 232`, `# fail 0`):

- `a guest may ask the companion where it is on, and nobody else gets that box`
- `what a guest asks goes out once, with its party, and what comes of it is on the wall`
- `a guest who asks again too soon reads why, and Send counts the seconds`
- `a guest is told what is not for guests, by the link and by the companion alike`
- `the page says what became of the question once its card is gone`

`cargo nextest run -p lumap-control --all-features -E 'test(/web::wire/)'` (not run):

- `a_guest_is_told_only_that_the_companion_can_be_asked` (new; without the change there is no key)
- changed: `the_full_view_is_slim` and `an_empty_state_has_every_key` count one key more (35)

`cargo xtask docs` (`site/docs` is stale until then).

## To check by hand in the app

- Companion on, a phone on the Guest link: the box is on the Room tab. "delete the scan" is refused
  under the box. Companion off: the box is gone.
- The owner's phone: Yes, No, and a question left for a minute.

## To check on the real rig

- One guest asks twice within 20 seconds with a second guest's phone beside it: after the session
  half, the first counts down and the second shows nothing.

## Least sure of

- Showing guests a box at all. A guest can have the companion say words on the wall (`say: ...`), as
  their link already allowed to whoever knew the address; a box makes it easy. If the owner does not
  want it, `"guest_ask": false` in `wire.rs` takes the box away and nothing else.
- Until the session half is written, a refusal inside the session (too soon, not for guests) still
  arrives as done, and the page says "Sent. Look at the wall for the answer.", which is where it is.
  Only a refusal by the link (the blocked words) shows on the phone.
- The page reads the seconds out of lumap's English sentence. A page test pins both.
- A yes says "You said yes.", never "Done": lumap also takes a yes it then sends to the computer.

## Left on the to-do

The companion's session side is another writer's (`crates/lumap-session/src/state/`):
`run_asked_command` in `companion_rights.rs` answers `Ok(true)` for `CompanionTell` and
`CompanionAnswer` also when the companion refused, so the phone is told it was done. For a guest
(`asker.is_guest()`) the refusal's own sentence must come back as `Err(why)`: the
`Verdict::Refused(why)` arm of `local_intent_allowed`, and the two "Only the owner..." answers of
`answer_companion_ask_in_words`. The wall and the status line stay as they are. Nothing else is
needed: `Tracked` turns the `Err` into the `done` event the page reads. Test, over the real socket
as `keyboard_companion_tests` does it: two guests' streams, two asks from one in 20 seconds, the
sentence on that stream and not on the other.

## Second reading 2026-12-22

**Send back: the guest's box waits for the session half and a decision.** Read, not built.

- What a guest's ask does today (`tell_companion_as`, `local_intent_allowed`): it is not only
  refused or answered, it **runs**. The first group is `DoesIt` for a guest: put, move or take away
  scene pieces, brightness, notes and timers, take any note off the wall, end quiet or focus and turn
  the scene's sound on, move the companion, say any words aloud (written only, in the quiet hours).
  One change in 20 seconds for each remembered phone; phones not remembered share one. Questions
  have no limit. A refusal runs nothing, and reaches the phone as done.
- What it cannot do: say yes, start a Claude run or spend (`handle_not_mine`,
  `companion_may_spend`), save, scan, go live, undo, or see through the camera. The words do enter
  the event feed an outside AI reads, with nothing saying that a guest wrote them.
- None of it is new: the link could send this before. The box makes it easy, so **it is off now**
  (`GUEST_ASK_BOX` in `wire.rs`); the page's half stays and its page tests turn it on themselves.
  The guide, the changelog and the to-do say so.
- The page builds the answer with `textContent` (`setText`); a guest gets no companion turns.
- The line after an answer on the owner's phone is sound: it says what was pressed, not what was done.

For the lane: `cargo nextest run -p lumap-control --all-features -E 'test(/web::wire/)'` first. Most
likely to fail: the key counts in `wire.rs`, clippy on a constant `false` in `&&`, the names list
(`docs/ordinary-names.txt` still has *Ask the companion*, which is still in `remote.html`).
