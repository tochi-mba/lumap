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

- `cargo nextest run -p lumap-session --all-features -E 'test(/assistant_chat/)'`: 7 tests.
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
