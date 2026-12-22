---
id: cues-edit-fast-and-keep-hand-work
title: Cues: Save what is on now keeps hand-written addresses
status: open
priority: 2
area: ui
files: [crates/lumap-session/src/state/cue_edits.rs, crates/lumap-session/src/plain_words.rs, crates/lumap-app/src/editor/panels/steps/show.rs, crates/lumap-app/src/editor/panels/steps/cue_keeps.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the show programmer and developer): 'Save what is on now into this cue' deleted
every address a person wrote into the cue by hand (`update_cue` in `cue_edits.rs` kept only the
big moment).

Split 2026-12-22. This is part 1 alone, and it is written; what is left is to build it, run its
tests and have someone who did not write it read it. The other parts are their own to-dos:
`cue-keys-back-stop-next-previous`, `cues-several-at-once`, `lumap-show-asks-before-the-wall-lights`
and `cue-save-line-undo-and-remove`.

Done: a cue with a hand-written address (one a new cue does not store) keeps it after *Save what
is on now into this cue*, from the button and from the menu, except that a colour or a speed takes
what is on now; an address a new cue does store is
updated; the status line says what changed and what was kept; one undo takes it back.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D6 decided and agrees with this to-do: the wall is black behind the recovery question, one key says yes, Escape is 'not now'. show-stop-save-and-crash owns the rule and the bullet about recover.rs 189 (audit U13).

Note (2026-12-22, worktree-agent-af89d3cc310e3400e): Written 2026-12-22, not built or run: see docs/plans/untested/cues-edit-fast-and-keep-hand-work.md
