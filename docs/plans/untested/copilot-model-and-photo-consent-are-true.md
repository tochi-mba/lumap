# copilot-model-and-photo-consent-are-true: the Co-Pilot's default model is claude-opus-5-6 (the model half only)

Written 2026-12-22. The Rust has not been compiled or run. The settings part rewrites a person's
settings file once, so build it, run its tests and have a second agent review it before it lands.

## Files changed

- `crates/lumap-session/src/assistant_anthropic.rs`: `DEFAULT_MODEL`, `OLD_DEFAULT_MODEL`, `FALLBACK_MODELS`.
- `crates/lumap-session/src/assistant_loop.rs`: 5.6 prices, checked 2026-12-22 against Anthropic's published pricing page.
- `crates/lumap-session/src/settings.rs`: an untouched old default moves on once and says so.
- `crates/lumap-app/src/editor/panels/assistant.rs`, `settings_claude.rs`, `steps/companion_tell_ui.rs`, and
  `crates/lumap-control/assets/remote-ask.js`: costs say "about".
- Tests beside them, `docs/interactive/co-pilot.md`, `docs/reference/cli.md`, `CHANGELOG.md`.
- The generated pages under `site/docs` need regenerating (`cargo xtask docs`).

## Tests written (name, and the exact command that runs them)

- `an_untouched_old_default_model_moves_to_the_new_one_once_and_says_so`,
  `a_model_chosen_by_hand_is_kept_when_the_default_changes`, `fallbacks_cover_the_current_models_newest_first`,
  and changed: `prices_follow_current_models`, `request_threads_tool_results_and_sets_current_model_options`,
  `native_copilot_runs_over_mock_sse_with_ghost_approval_and_undo`:
  `cargo nextest run -p lumap-session --all-features -E 'test(/assistant|settings/)'`
- Changed: `settings_claude_key_and_companion_card_cost_and_queue_are_visible` and the tests in `cli_assistant.rs`:
  `cargo nextest run -p lumap-app --all-features -E 'test(/companion_tests|cli_assistant/)'`
- The phone's Ask tab, run already: `node --test tests/remote/*.test.mjs` gave `tests 99`, `pass 99`, `fail 0`.

## To check by hand in the app

- Start with a settings file holding `[assistant]` and `model = "claude-opus-5-5"`: the notice shows once, and not on
  the next start. Put the old model back by hand: it stays.
- Ask the Co-Pilot something with a real key (this costs money).

## To check on the real rig

Nothing.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- `settings.rs`, `with_current_model`: every settings file without the marker is written back once at load. Keys this
  version does not know are lost then, as on any save.
- `model_default_moved`: a person who chose `claude-opus-5-5` by hand before this version cannot be told from one who
  never chose, and is moved once.
- The notice goes through `panels.error`, so it looks like an error.
- Not every account with zero data retention may use `claude-opus-5-6`. Where Anthropic refuses it, lumap does not
  switch back by itself.
- No live request was made with `claude-opus-5-6`.

## Left on the to-do

- A model picker in Settings, with a calmer place for the notice.
- Prices: Haiku 5.5 past 100,000 prompt tokens is $0.50/$2.50, not $0.10/$0.50. (Cache reads are
  no longer on this list: `assistant_prices.rs` has each model's own price.)
- The room photo consent (no code attaches a photo) and the lab's camera wording and self-granted camera view.

## Proved 2026-12-22

Merged as 5ecdbea5. The lane did not write the change, but it did write the fixes below, and nobody
else has read those yet.

Run on this tree, before the other changes of the batch were merged:

- `cargo check -p lumap-session --all-features --tests`: `Finished` in 8m 34s.
- `cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/assistant|settings/)'`:
  `117 tests run: 116 passed, 1 failed, 1748 skipped`. The failure is
  `private_here::tests::a_show_saved_after_the_settings_file_went_loses_nothing`, on the list of tests that already
  failed; it stops on `safety_sources` in a show file, which this change does not touch.
- `node --test tests/remote/*.test.mjs`: `tests 220`, `pass 220`, `fail 0`.
- Not run yet: the `lumap-app` tests this change edits (`companion_tests`, `cli_assistant`).

Fixed:

- Prices moved to `assistant_prices.rs` on this branch, and without rows of their own Opus 5.6 would have been priced
  at $5/$25. Both 5.6 models are there now, cache prices too, and the old table in `assistant_loop.rs` stays gone.
- `settings.rs` came to 1014 lines: the move is in `settings_model.rs`.
- A settings file with an unreadable value moves the model and says both in the same start, instead of one start later.
- `lumap scans` loaded the settings and dropped what loading said, so the notice could be lost. It prints it now.
- The changelog said a model you chose yourself is kept, which is not so for `claude-opus-5-5`. The guide said accounts
  with zero data retention cannot use 5.6; Anthropic's page says that not every such organization is eligible.

Review:

- Read on Anthropic's public pages on 2026-12-22, not only reported by the writer: the 5.6 prices with their cache
  prices, both models in the refusal-fallback lists, and the ids.
- Would each test fail without the change? Yes for the move, the fallback list, the default model and the Opus 5.6
  price. The Sonnet 5.6 input and output price would pass anyway (the general `sonnet-5` row has the same); its cache
  price would not. `a_model_chosen_by_hand_is_kept...` guards against moving too much.
- The rewrite: a missing file writes nothing. A held file is not written, and the notice comes back each start. A file
  that has the marker, as any later lumap writes, is not touched. An older file loses keys this version does not know
  and any comments, as on every save.
- Moving a hand-picked 5.5: acceptable. The two cannot be told apart, the price is the same, it is said, and it can be
  put back. Someone who writes 5.5 by hand into a file without the marker is moved once more.
- The notice is in the error banner, where every settings message goes. It is not an error; a calmer place is still
  to do.

Not proved here: the two checks by hand above, and a real request to `claude-opus-5-6`.

## Reading of the lane's fixes 2026-12-22

By an agent who did not write them.

Read only; nothing built or run. Read: 30167f10, 2a6c0f3e, 96d9a4b2, ae25372c, the hand-merged parts of 5ecdbea5
(prices were added in the merge itself, not in a later commit), and the docs commits 424ff4d6, 17293abe (file list
only), acb7c758.

### 1. Prices (5ecdbea5, crates/lumap-session/src/assistant_prices.rs:33-58)
USD per million tokens: input / output / 5-minute cache write / cache read.
- fable-5-2, mythos-5-2: 8 / 40 / 10 / 0.20
- fable-5-1, mythos-5-1: 10 / 50 / 12.50 / 0.25; other fable, mythos: 10 / 50 / 12.50 / 1.00
- opus-5-6 (added), opus-5-5: 4 / 20 / 5 / 0.20
- opus-4-1, 4-0, 4: 15 / 75 / 18.75 / 1.50; other opus: 5 / 25 / 6.25 / 0.50
- haiku-5*: 0.10 / 0.50 / 0.125 / 0.01; other haiku: 1 / 5 / 1.25 / 0.10
- sonnet-5-6 (added), sonnet-5-5: 2 / 10 / 2.50 / 0.10; other sonnet-5: 2 / 10 / 2.50 / 0.20
- anything else: 3 / 15 / 3.75 / 0.30
Arithmetic (lines 70-83) is right: each kind at its own rate, divided by 1,000,000 once, nothing swapped; thinking is
in output. No slip or duplicate. In/out prices also agree with the Claude API reference bundled with this session
(cached 2026-12-10), as do the 5.6 cache reads.
Unknown model: never zero and never "unknown"; priced silently as Sonnet 4.6 (an unknown opus as Opus 5).
Haiku 5.5 over 100,000 prompt tokens is counted five times too low (0.50/2.50 is right); known, on the to-do.

### 2. settings.rs (30167f10; 988 lines now)
move_old_default_model and with_current_model went to settings_model.rs with the same logic. The sentence lost "Nothing
else in your settings changed." No default, serde attribute, field order or migration changed in the move.
Not byte for byte, by the merged change's design: a file with [assistant] and no model_default_moved is rewritten once
at load, with the marker and missing defaults added; unknown keys and comments go. A file with the marker, or without
[assistant], is not written.
Only behaviour change: settings.rs:790, the damaged-value path moves the model in the same start, before the save it
already did. The original is still copied aside first, and a held file is still not written.

### 3. The notice
lumap scans (cli_scans.rs:69-72) prints it on standard output before the list; the editor shows it in the error banner
(editor/mod.rs:266). It names models, setting names and the set-aside file's name only: no key and no folder. A setting
name that is itself a map key could be any text from the person's own file. The scans listing could already rewrite an
old settings file, since Settings::load did the same; the lane added no write.

### 4. Sentences: both true now (CHANGELOG.md:240, but see the first item under "Can wait", docs/interactive/co-pilot.md:11-12).

### 5. xtask
names_tests.rs:119-125: the old test was wrong (test_shot.rs is an app card). The new rule is the one of_the_app
filters by, so that half cannot fail by itself; is_for_tests has its own test in docs_labels_tests.rs, and the new
"test shot" line is a real check. prints.rs:49-52: an example bench whose output is its numbers, like its neighbours.

### 6. Beyond a fix: nothing.

### 7. Limits: settings.rs 988 of 1000, 12 lines left.

### Can wait
- One way to lose the notice is left: editor/mod.rs:193-194 loads the settings (the move is saved there), then
  first_show(..)? ends the run if the show file cannot be opened. The next start is quiet, so the model changed unsaid.
- The plan's "Left on the to-do" still says CACHE_READ_MULTIPLIER is wrong for some models; per-model cache prices
  replaced it. Its line 44 still says Anthropic refuses 5.6 for zero data retention, which line 77 corrects.
- lumap-app tests (cli_assistant, companion_tests) are recorded as not run, and no test covers the scans notice.

READY.

### On CI, 2026-12-22

Run 51139162472 on `96ba870a` (branch `todos/lead-batch1`): *Format, clippy, docs*, *Website* and *Licences* pass.
Linux tests, all features: `6262 tests run: 6225 passed, 37 failed, 18 skipped`. The 37 names are the 37 that fail on
the base; none is new. Windows and macOS were not run.
The `lumap-app` tests of `cli_assistant` and `companion_tests` pass there; they were not run locally.
