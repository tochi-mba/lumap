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
- Anthropic refuses `claude-opus-5-6` for accounts with zero data retention; lumap does not switch back by itself.
- No live request was made with `claude-opus-5-6`.

## Left on the to-do

- A model picker in Settings, with a calmer place for the notice.
- Prices: Haiku 5.5 past 100,000 prompt tokens is $0.50/$2.50, not $0.10/$0.50. `CACHE_READ_MULTIPLIER` (0.05) is
  right for Opus and Sonnet 5.5/5.6 only; Fable 5.1/5.2 is 0.025 and the other models are 0.1.
- The room photo consent (no code attaches a photo) and the lab's camera wording and self-granted camera view.
