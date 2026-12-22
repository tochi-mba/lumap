---
id: sketch-and-votes-end-with-the-party
title: Four small things left after the party work: dropped rules' holds, follower pins, cue triggers by name, the consent book's lock
status: open
priority: 2
area: remote
files: [crates/lumap-core/src/project/rewrite_extra.rs, crates/lumap-core/src/project/validate.rs, crates/lumap-session/src/consents.rs]
depends: []
added: 2026-12-21
---
Left from queued-join-after-partys-over (2026-12-21), which stamped GameJoin and GameInput with the Party's over count. RemoteCommand::Sketch from a Guest link has no count: a stroke queued before Party's over is still drawn and a kept stroke stays on the wall. Crowd votes and cheers (crowd.rs, state/crowd.rs about 277) still count once if the round is open: stamp them or end the open round at Party's over. The host-only restart check in apply_phone_seat_input is a third copy of roles::may_change_round. Also from delete-clears-cues-maps-and-rules: a rule forget_id drops can leave a hold in extra.rules_held naming it, saved atmospheres keep follower pins of a dropped slot, and validate() matches a rule's cue trigger by name while forget_id matches the id only. From the consents work: ConsentBook::load_saying should run under a lock the caller holds so gate decides on the read it writes.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## What is left, checked against the code on 2026-12-22

The title's fault (a stroke or a vote sent just before Party's over) is done, by the two notes below. What the notes leave is four small things that are not about the party. Check each first; some may be done already:

1. A hold in `extra.rules_held` naming a rule that `forget_id` dropped. `crates/lumap-core/src/project/rewrite_extra.rs` now sweeps `rules_held` holds and `custom_atmospheres` when an id is forgotten, and `forget_extra_tests.rs` tests "rules_held": this and item 2 may be finished. Read the tests; if they cover it, strike both here.
2. Saved atmospheres keeping follower pins of a dropped slot (same file, `self.atmosphere(a)`).
3. `validate()` matches a rule's cue trigger by name while `forget_id` matches by id: `crates/lumap-core/src/project/validate.rs`. Make them agree, with a test where a cue is renamed and one where two cues share a name.
4. `ConsentBook::load_saying` (`crates/lumap-session/src/consents.rs`, about line 463) should run under a lock the caller holds, so the gate decides on the read it writes. A test with two threads, or a design that makes the race impossible.

`files:` names `crates/lumap-control/src/web/types.rs`, which was the finished part: change it to the files above when taken.

## Done looks like

Each of the four either has a test that fails without the fix, or a line here saying where it was already fixed. Then this task is deleted; the title no longer describes what is left, so do not leave it half open.

## UI/UX

Mostly none. Item 3 is seen: deleting or renaming a cue must not leave a rule that says it fires on a cue that is gone; the rule's row should say "Its cue was deleted" with *Choose another* (check what `validate()` reports today and keep its words). Item 4 is about what a phone or an outside AI may do, so it needs a reviewer who did not write it. CHANGELOG only if a person would notice.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-21, claude/lumap-todos-1f7576): 2026-12-21: the first part is done (every guest command is stamped with the party, RemoteCommand::OfParty; an open crowd round ends uncounted at Party's over). Left: the forget_id / rules_held / atmosphere pins / validate() cue-trigger item and the ConsentBook::load_saying lock item. The game-restart check (player_seats.rs about 343) differs from roles::may_change_round on purpose: aligning them makes restart stricter for the host mid-round.

Note (2026-12-22, lumap-todos): 2026-12-22: the stroke and vote part is done and tested, for an invited guest too. Left only: rules_held after forget_id, pins in saved atmospheres, cue triggers matched by name in validate(), and the lock round ConsentBook::load_saying.

Note (2026-12-22, party-and-friends): Written 2026-12-22, not built or run: see docs/plans/untested/sketch-and-votes-end-with-the-party.md. The stroke and vote part was already in the code; a refused one is now answered in words instead of as done. Left: the four numbered items above, not started. validate() still matches a rule's cue trigger by name as well as id, and gate() still reads the consent book without the lock.
