---
id: xtask-finds-code-nothing-calls
title: The check before a push fails on public code that nothing calls
status: open
priority: 3
area: xtask
files: [xtask/src/uncalled.rs, xtask/src/uncalled_tests.rs, xtask/src/main.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** A review on 2026-12-20 counted 356 public items with no caller outside tests; several were controls that did nothing. `cargo xtask check-uncalled` (`xtask/src/uncalled.rs`) lists them and fails when there are any, but it is written, not built or run, and `cargo xtask ci` does not run it: today's tree would fail. (`lints-and-splits-mean-something`, now split up, quoted the same number and left this part here.)

**What a person meets.** Controls that do nothing reach them because nobody is told that the code behind has no caller.

**What is left.** The gate is never written first, so this part is built, tested and reviewed by a second agent before it lands:

1. Run `cargo xtask check-uncalled` on the tree and read a sample of what it names against the code.
2. Add the list of allowed items to `xtask/src/uncalled.rs`, each with its reason (a fake that other crates' tests use, code waiting for a named to-do). An allowed item that is in use again, or gone, fails too, so the list only gets shorter. A count for each crate is not enough: it lets a new one in for each one removed.
3. Call `uncalled::run` from `ci()` in `xtask/src/main.rs`, and add a test that today's tree passes, as `prints.rs` has. If CI's lint job is to run it by itself, that is a step in `.github/workflows/ci.yml`.
4. Then the list, a crate at a time, as to-dos of their own: call it, make it private, or remove it.

**Done looks like.** `cargo xtask ci` fails on a new public item used only by tests or by nothing, and says file, line, name and what to do. The list of allowed ones gives a reason for each and may only get shorter.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Owner decision.** none of D1 to D14 binds it.

**Split when taken.** 1. The gate, with today's list allowed (1 to 3 above). 2. The list, a crate at a time.

## Docs & ADRs to update

- `CONTRIBUTING.md`, `CLAUDE.md` (the list of what `xtask ci` runs).
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, worktree-agent-a01b980fad80a860b): Written 2026-12-22, not built or run: see docs/plans/untested/xtask-finds-code-nothing-calls.md
