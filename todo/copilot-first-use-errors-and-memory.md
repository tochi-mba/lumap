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
Audit 2026-12-22 (the Co-Pilot, the lab and MCP), read from the code, not run. The drawer never says a key is missing, what it costs or where to get one; a wrong key, no network and a busy API show raw text ('authentication_error: ...', curl lines) with no retry. Each Ask starts with history: Vec::new() and clears the previous steps, so a follow-up has no context (assistant.rs 598, 571). The Co-Pilot has no daily cap and the prompt queue is unbounded with a full budget per run (assistant.rs 565, 587); Settings shows Co-Pilot spend against the companion's limit (settings_claude.rs 158). Design from prompt rewrites every surface on one click with no approval card and is outside 'Undo Co-Pilot changes' (panels/assistant.rs 142, assistant_tools.rs 474). The CLI ignores the saved key (cli_assistant.rs 189); Test saves before testing and ignores a save failure; a max-tokens cut-off shows as done; query results reach Claude without a data fence. UI/UX: an empty state with three steps and a link; each error in words with Try again; the conversation is kept until 'New chat'; a daily cap with the spend shown; every change set is a card with Keep / Undo, design-from-prompt included. Done: UI tests for no key, wrong key, offline; a follow-up test; the cap stops a run with words.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
