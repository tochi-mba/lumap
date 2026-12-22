# copilot-first-use-errors-and-memory

Written, not built: nothing here has been compiled or run (only `rustfmt`).

## Files changed

- `crates/lumap-session/src/assistant_chat.rs` (new): the chat, errors in words, Try again, the
  Co-Pilot's day limit, the queue's limit. `assistant_chat_tests.rs` (new).
- `crates/lumap-session/src/assistant.rs`: a run sends the chat, checks the day limit first, and
  every failed run goes through `run_failed`; the phone gets the words. The canned scan-review
  question no longer fills the question field (the chat shows it).
- `crates/lumap-session/src/assistant_companion.rs`: a companion run files the Co-Pilot's last
  question away, and says a failure in the same words.
- `crates/lumap-session/src/assistant_loop.rs`: an answer cut off at `max_tokens` ends as an error
  with words, except for the companion. `lumap assistant chat` therefore exits 1 on one (it still
  saves what was approved).
- `crates/lumap-session/src/settings.rs`, `settings_cautious.rs`, `settings_tests.rs`:
  `assistant.copilot_day_limit_usd`, $5 unless set, 0 for no limit.
- `crates/lumap-app/src/editor/panels/assistant.rs`, `settings_claude.rs`: the drawer and Settings.
- `crates/lumap-app/src/editor/ui_tests/copilot_first_use_tests.rs` (new), `ui_tests/mod.rs`,
  `companion_tests.rs`: one assertion changed. It pinned the fault the to-do names (Settings
  measuring the whole day's cost against the companion's limit).
- `docs/interactive/co-pilot.md`, `CHANGELOG.md`. Site docs not regenerated: `cargo xtask docs`.
  No What's new entry: the 0.17 page does not exist yet.

## Tests written

- `cargo nextest run -p lumap-session --all-features -E 'test(/assistant_chat/)'`: 9 tests.
- `cargo nextest run -p lumap-session --all-features -E 'test(/the_copilots_day_limit_is_kept/)'`
- `cargo nextest run -p lumap-app --all-features -E 'test(/copilot_first_use/)'`: 5 tests.
- Changed: `cargo nextest run -p lumap-app --all-features -E 'test(/settings_claude_key_and_companion_card/)'`
- Neighbours to run with them: `cargo nextest run -p lumap-session --all-features -E 'test(/assistant|settings/)'`
  and `cargo nextest run -p lumap-app --all-features -E 'test(/batch5|companion|layout|disabled_reason|a11y/)'`

## To check by hand in the app

- With no key: open Menu > Lumap Co-Pilot. The card, *Get a Claude key* (does the page open?), and
  *Open Settings*: on a small window, does the drawer cover part of Settings?
- With a wrong key, then with the network off: ask, read the words, press *Try again*.
- Ask, then ask a follow-up; does the list scroll to the newest? *New chat*, and ask again.
- The drawer on a low screen with an approval card and a ghost up: are Approve and Deny in reach?

## To check on the real rig

Nothing: it draws nothing on the wall. The companion speaks the new words when a run fails.

## Least sure of

- The API's error types were checked against platform.claude.com/docs/en/api/errors. The wording
  matched for an empty account ("credit balance", "usage limits") is from memory, not from a page.
- `KEYS_URL` answers with a redirect to Anthropic's key page; what a signed-out person sees there
  was not looked at.
- The $5 day limit is a choice made here. It is new for everybody: a person who spends more in a
  day is now stopped, and told where to raise it.
- The chat is kept when another show is opened, so Claude can be told about the last one.
- A question asked from the phone joins the same chat and shows in the drawer.
- UI tests find the drawer's controls by exact label; a label drawn twice would make them panic.

## Left on the to-do

Design from prompt's card and undo, undo across a whole chat, the CLI and *Test* with the saved key,
a fence round query results, and an unreadable day's spend against the new limit.

## Second reading

By an agent that did not write it. Read against the source; nothing built or run (only `rustfmt`).

Checked: names, signatures, imports, visibility, borrows, struct literals (all of
`AssistantSettings` use `..default()`; the container's `serde(default)` fills the new setting for old
files), file lengths (`assistant.rs` 985, `settings.rs` 983), the callers of `start_capped`, the
queue, the history as sent, the loop's budget sizing, the UI tests' helpers. The model, price and
API client files (`assistant_prices.rs`, `assistant_anthropic.rs`, `assistant_request_size.rs`) are
untouched.

- Chat memory: cut by characters, never by byte; whole question-and-answer pairs only, so the turns
  alternate; text only (no pictures, tool results or key); *New chat* empties it. Every way to
  queue goes through `start_capped`, so five is the most.
- `lumap assistant chat` exiting 1 on a cut-off answer: nothing in CI, `scripts/`, `xtask`, the
  skills, the installer or the tests runs it.
- The changed assertion in `settings_claude_key_and_companion_card_cost_and_queue_are_visible` did
  pin the fault: Settings set the whole day's cost against the companion's limit. The companion
  card's own line is still asserted.

Fixed:

- A day limit below zero, not a number or endless in the settings file took the limit away. Now
  only exactly 0 means no limit; the rest let nothing be spent (`copilot_day_limit`). Test:
  `a_limit_that_makes_no_sense_stops_the_co_pilot_and_never_frees_it`.
- *Try again* on a question the companion handed over dropped the companion's day limit and could
  spend a whole run budget. The question now keeps that limit. Test:
  `trying_a_companions_hand_over_again_stays_under_the_companions_limit`.
- A comment in `settings_cautious.rs` said nothing more is spent that day, which is not so for the
  Co-Pilot; the guide now says terminal runs are not in the day's count.

Doubts:

- `assistant_chat.rs` `trouble`: an empty or capped account is told from a phrase. "usage limits" is
  in Anthropic's errors page (read 2026-12-22), which says not to match it but to read
  `error.details.error_code` (`enforced_spend_limit_reached`); `assistant_anthropic.rs` `event` drops
  that field. "credit balance" is from memory, not found on that page. If a phrase misses, a 400
  shows Anthropic's own sentence and a 429 says to wait a minute, which would be wrong advice.
  Everything else rests on documented error types or lumap's own sentences.
- `settings_claude.rs`: the slider starts at $0.50 and egui clamps, so opening Settings turns a
  hand-written 0 (no limit) into $0.50, and more than $20 into $20. Safe side, but silent. The
  companion's slider does the same. A large finite number in the file is obeyed until then.
- A hand-over from the companion joins the drawer's chat, so what was asked in the drawer is sent
  along with it and its answer may be said aloud in the room.
- With the day limit reached or a refused key, waiting questions fail one after another and only the
  last can be tried again.

To build and test before it lands (spending and a saved setting are not written-first): the day
limit and its test, both new tests above, *Try again*, the settings round trip and the cautious side,
the cut-off answer in `assistant_loop.rs`, and the history in the request. Run all of
`test(/assistant|settings/)` in lumap-session, then the UI tests listed above. The drawer's words and
layout can follow the usual lane.

Verdict: ready to build. Not to be merged before those pass.
