---
id: opened-safety-copy-is-autosaved-somewhere
title: A safety copy opened while the show's folder is away is still autosaved
status: open
priority: 1
area: session
files: [crates/lumap-session/src/state/keep.rs, crates/lumap-session/src/state/session.rs]
depends: [autosave-failing-does-not-retry-every-frame, a-show-that-will-not-open-says-so]
added: 2026-12-22
---
Found 2026-12-22 by the agent that merged a-show-that-will-not-open-says-so with autosave-failing-does-not-retry-every-frame, by reading, not run. When the show's folder is gone (a network share or a stick that is away) and the person opens the copy lumap kept in its safety-copies folder from the card that says the show would not open, their new edits are autosaved nowhere: the copy they opened is deliberately not written over (that is the rule of the first change), and the folder the autosave would go to is the one that is away. Nothing is overwritten and the notice says to use Save As, but the second change promises that there is always a copy, and a crash before Save As loses the edits. The lead's decision: the batch lands as it is, and this is its own task. Done looks like: edits made to an opened safety copy are autosaved to a NEW file beside it in the safety-copies folder (never over the opened copy, never over an older copy), the notice says where in plain words (the folder's name, not a whole path), Save As still moves the work to a place the person chose and then the new safety copy is removed only after the saved file is written and flushed; if the safety-copies folder cannot be written either, lumap says so once and keeps saying it in the status line, and closing asks. A test opens a show from a folder that then goes away (the neighbours in state/keep tests make a folder unwritable in a way that also holds for root), opens the safety copy from the card, edits, lets the autosave time pass on the test clock, and finds the edit in a new file in safety-copies with the opened copy unchanged byte for byte. UI/UX: one calm line, no dialog while a show is live; the two REX colours only.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a023d2264b495b5d9): Written 2026-12-22, not built or run: see docs/plans/untested/opened-safety-copy-is-autosaved-somewhere.md

Note (2026-12-22, last-reader-a023): Last reading 2026-12-22: STOP. An empty file that only holds a name (write_new_safety_copy) is taken for a show by put_live_into_autosaves (state/keep.rs) and Left::write (state/left_shows.rs): it is written back as a show with nothing in it, offered before the older good copy, or put over another window's copy just made. Test first: an empty second copy, a live change, then what is offered. See the plan, Last reading.
