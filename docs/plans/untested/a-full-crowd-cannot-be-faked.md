# a-full-crowd-cannot-be-faked: one phone cannot use up every place in the crowd vote

A dangerous kind (what a guest's link may do). **Nothing here has been compiled or run.** It must
not land before a second reader has read it and the commands below pass.

What was chosen, and why (`CrowdAggregator::admit` in `web/crowd.rs`):

- No fixed number of places per address, which the to-do asked for: any number low enough to stop a
  script would turn away a real crowd behind one router. While a place is empty anybody gets it.
- When all 256 are taken, a new phone gets a place that never voted or cheered, then one quiet for
  three rounds and 30 seconds, then one of an address holding at least two more than the newcomer's.
- A place given away takes its vote in the open round with it. Otherwise phones taking turns in one
  place could vote without end.

## Files changed

- `crates/lumap-control/src/web/crowd.rs`, `batch7_routes.rs`, `mod.rs` (each crowd action is queued with
  its address, `CrowdRouteAction::From`)
- `crates/lumap-session/src/state/crowd.rs` (gives the place first; the words when there is none)
- Tests: `web/crowd_places_tests.rs` (new), `web/phones_owner_tests.rs` (one `mod` line),
  `lumap-session/src/state/player_seats_party_tests.rs`
- `docs/interactive/phone-remote.md`, `CHANGELOG.md`, the to-do

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-control --all-features -E 'test(/crowd/)'`:

- `a_script_that_fills_the_crowd_leaves_a_whole_party_behind_one_router_its_places` (over the socket:
  300 made-up phones, then 40 at one other address): before, none of the 40 votes counted.
- `places_that_vote_go_to_other_addresses_only_until_the_shares_are_even`,
  `a_place_gone_quiet_is_given_to_a_new_phone_even_at_the_same_address`: before, a full crowd stayed
  full until the next game.
- `a_full_crowd_of_single_phones_turns_nobody_out`: guards the rule itself (one place each is fair).

`cargo nextest run -p lumap-session --all-features -E 'test(/crowd|party|watch/)'`:

- `a_flood_of_made_up_phones_leaves_a_new_phones_vote_its_place` (the editor; the new phone over the
  real socket): before, its vote was refused.

Then clippy for both crates, and `cargo xtask docs`: the generated `site/docs` pages need regenerating.

## To check by hand in the app

- Start a game, watch from two phones, vote from both: both count, as before.

## To check on the real rig

- Nothing special to the rig.

## Least sure of

Attack cases thought of, and what happens:

- **A script behind the same router as the guests** that votes with every place every round: the
  others behind that router get no place while it goes on. lumap cannot tell them apart. A script
  that only watches, or that stops voting, holds nobody out.
- **A script at an address of its own** can hold up to half the places against one router's crowd,
  so a party of more than 128 phones behind one router can lose places to it. It can also cast up to
  256 votes a round when nobody else is there: one person with many names still outvotes a room.
  That was so before and is not this to-do.
- **A script with many addresses** gets a share for each.
- A guest who watched and never voted can lose the place to a newcomer. They notice nothing: their
  first vote gives them another. The count of watching phones can be one too low until then.
- `admit` takes a lock and looks through 256 places, only for a new phone when the crowd is full.

Lines most likely not to compile or pass: `min_by_key` over a tuple with `Reverse` in `admit`; `s.spawn(one)`
in the test's `watch` (the closure must be `Copy`); the socket test makes about 440 requests, six at a
time for the watching, and the server's door looks for new ones every 50 ms, so it may take several
seconds.

## Left on the to-do

- For the phone page's writer, `assets/remote-crowd.js`: when a vote's or Watch's `error` starts with "The
  crowd is full for a moment.", show "The crowd is full for a moment. Trying again..." and ask again
  after 3 seconds while the same round is open, at most three times, then the words as they are now.
- `tests/remote/crowd.test.mjs` still names the old words, "Crowd voting is full right now.", as a made-up
  answer: it passes, but should say the new ones.
- The owner's line on the remote card.

## Second reading 2026-12-22

By an agent that did not write it; nothing compiled or run. Nothing to fix.

- **Can one phone throw out other people's votes by joining again and again?** Not on a home network, where each phone
  has its own address: a place in use is only taken from an address that holds at least two more than the
  newcomer's, so a guest with one place never loses it while they vote. Against more than 128 guests behind one
  router, a script outside it can take places until both sides hold half, once, and each lost vote is lost without a word on
  that phone. After that every join is refused.
- **A script behind the guests' own router** that votes with every place every round does shut new guests there out. It
  must send 256 votes every 10 seconds. That is the writer's own doubt, and is right; nothing lumap knows tells them apart.
- A guest's place that is unused or quiet can go to a script that votes with all of its own; the guest's next vote takes one
  back from it.
- Read as the compiler: `spawn(one)` (the closure holds only references, so it is `Copy` and `Send`), `min_by_key` (its key
  borrows nothing), every match on `CrowdRouteAction`, and that an action is wrapped once (Watch goes its own way).
- For the lane: `cargo check -p lumap-control --all-features --tests`, then the commands above. The slowest is the socket
  test; if it fails, look first at its time.
