# ambient-followers-lose-the-dead-wait

Written 2026-12-22, not built or run.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/ambient/followers.rs`: the *Stay before switching* row
  is gone.
- `crates/lumap-session/src/state/ambient_follower.rs`: `feed_follower_position` is gone, with what
  only it used (`point_in_polygon`, the runtime's `pending_zone` and `focus_pos`). Followers read
  the place presence saw, as the app did already.
- `crates/lumap-core/src/follower.rs`: comments only. `dwell_ms` stays in the show file's format:
  without it `parts_lost` would warn that saving an older show loses it.
- `crates/lumap-session/src/state/ambient_follower_tests.rs`, `state/notify_tests.rs`,
  `crates/lumap-app/src/editor/ui_tests/ambient_tests.rs`: see below.
- `tryout/room-mode-followers-zones-and-snapshots.md`: says the setting is gone.

## Tests written

- `follower_fine_tuning_has_no_wait_that_does_nothing_and_an_old_show_opens_without_a_word`:
  `cargo nextest run -p lumap-app follower_fine_tuning_has_no_wait`. Fails without the change.
- `a_wait_saved_in_an_older_show_does_not_hold_a_follower_back`:
  `cargo nextest run -p lumap-session a_wait_saved_in_an_older_show`. A guard: it would pass before
  the change too, since the app never read the value. It takes the place of
  `dwell_prevents_jitter_on_brief_zone_glance`, which tested only the function the to-do removes.
- Three tests that fed a place through the removed function now feed it through presence, with
  their asserts unchanged: `zone_presets_crossfade_smoothly_without_restarting_sources`,
  `pin_here_locks_follower_across_zone_transitions_until_unpinned`,
  `focus_freezes_non_pinned_followers_and_resumes_cleanly_on_exit`:
  `cargo nextest run -p lumap-session -E 'test(ambient_follower) | test(focus_freezes)'`

## To check by hand in the app

Ambient, add a follower, open *Follower fine tuning*: *Crossfade speed*, then *Switch margin*, then
the room zone presets, and no gap where the row was.

## To check on the real rig

Nothing new: a follower moves as it did.

## Least sure of

- That the kittest finds exactly one node named *Crossfade speed*: it is a slider with a value box,
  and only the one with the response's id should take the label's name.
- That the demo show opens with nothing put right (`repaired` empty); read in `repair`, not run.

## Left on the to-do

- `docs/ordinary-names.txt` (held by the first crew): delete line 2031, `Stay before switching`.
  Until then the names check of `cargo xtask check-site-docs` fails with "is on no page and no
  screen now: delete it here".
- `CHANGELOG.md`: the line below, by the lane. No What's new entry: the setting never did anything.
- The sheet in `tryout/` lists this to-do in its `todos:`; it goes when the to-do is done.

## Changelog line

*Stay before switching* is gone from *Follower fine tuning*: it never did anything. Shows that hold a value for it open as before.
