---
id: copilot-first-use-errors-and-memory
title: Co-Pilot: it says a key is missing and what it costs, errors have a next step, and a follow-up remembers
status: open
priority: 2
area: assistant
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the Co-Pilot, the lab and MCP). Written 2026-12-22, not built or run (docs/plans/untested/copilot-first-use-errors-and-memory.md): the no-key card with its link and cost, errors in words with Try again, the chat until New chat, a cut-off answer that is not shown as done, five questions at most in the queue, and the Co-Pilot's own day limit beside the companion's in Settings.

What is left, each its own change:

1. Design from prompt rewrites every surface on one click with no card and is outside 'Undo Co-Pilot changes' (panels/assistant.rs, assistant_tools.rs design_from_prompt; ordinary Undo does take it back). UI/UX: a card with Keep / Undo, as for every other change set. It touches undo, so it is built, tested and reviewed, never written first. Done: a UI test that Undo Co-Pilot changes takes a design back and keeps a later edit of the person's.
2. Undo Co-Pilot changes reaches only the last run: each new question empties the ledger (assistant.rs start_capped). Now that a follow-up belongs to the same chat, it should reach back to New chat. Undo too, same rule.
3. The key (secrets: reviewed, not written first): `lumap assistant chat` ignores the key saved in Settings (cli_assistant.rs, CurlTransport::from_env) and prints raw errors; Test saves the key before testing it and ignores a save that failed (settings_claude.rs spawn_test_claude_key).
4. What `lumap_query` returns (names in a show somebody sent you) reaches Claude as it is, with no fence saying it is data, unlike the show notes (assistant_notes.rs as_user_turn is the pattern).
5. When the day's spend in the settings file cannot be read, today counts as spent up to the companion's limit only (settings_cautious.rs), so the Co-Pilot may still spend up to its own.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a405f6a10bfb94647): Written 2026-12-22, not built or run: see docs/plans/untested/copilot-first-use-errors-and-memory.md
