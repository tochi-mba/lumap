---
id: xtask-finds-code-nothing-calls
title: The check before a push fails on public code that nothing calls
status: open
priority: 3
area: xtask
files: [xtask/src/main.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** A review on 2026-12-20 counted 356 public items with no caller outside tests; several were controls that did nothing. No check looks for this. (`lints-and-splits-mean-something`, now split up, quoted the same number and left this part here.)

**What a person meets.** Controls that do nothing reach them because nobody is told that the code behind has no caller.

**Done looks like.** `cargo xtask ci` runs a check that lists public items used only by tests and fails on a new one. A list of allowed ones gives a reason for each and may only get shorter. Its own tests hold a small crate with one used, one unused and one test-only item. It must be quick and say file, name and what to do: "call it, make it private, or remove it".

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Owner decision.** none of D1 to D14 binds it.

**Split when taken.** 1. The check, with today's list allowed. 2. The list, a crate at a time.

## Docs & ADRs to update

- `CONTRIBUTING.md`, `CLAUDE.md` (the list of what `xtask ci` runs).
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
