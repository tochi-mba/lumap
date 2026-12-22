---
id: long-function-allows-only-get-fewer
title: The check before a push fails when an allow for a long function is added
status: open
priority: 3
area: xtask
files: [xtask/src/main.rs, xtask/src/prints.rs, CONTRIBUTING.md]
depends: [allows-that-excuse-nothing-go]
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** `cargo clippy` refuses a function over 100 lines or with more than 8 arguments, and an attribute above it switches that off without a word: 165 for `too_many_lines`, 89 for `too_many_arguments`, and none of them gives a reason. On 2026-12-20 a review counted 123 and 85 in production code; two days later it is 128 and 88. The longest is about 670 lines (`apply` in `crates/lumap-app/src/editor/lab/act.rs`). Nothing in `xtask` counts them.

**Done looks like.** A new step in `cargo xtask ci`, a module beside `xtask/src/prints.rs`, counts `allow` and `expect` for these two lints in production code and compares the counts with two numbers kept in that module. More than the number fails, naming the lint, both counts and what to do: "split the function, or group its arguments in a struct". Fewer also fails, and says to lower the number, so it can never drift back up. Someone who really must add one raises the number in the same change, where a reviewer sees it. Start from the counts `allows-that-excuse-nothing-go` leaves.

**How it is proved.** The module's own tests hold small made-up sources: one allow too many fails, one fewer fails with the other message, an allow in a comment, in a string or in a test file is not counted, and an attribute spread over several lines is. A last test runs it over the tree.

It does not cover file lengths (`file-lengths` does), nor uncalled code (`xtask-finds-code-nothing-calls`).

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: yes.** This changes what `cargo xtask ci` refuses. It is never written first: build it, run the whole gate, and have it reviewed by someone who did not write it before it lands.

## Docs & ADRs to update

- `CONTRIBUTING.md` and `CLAUDE.md`: the list of what `xtask ci` runs.
- `CHANGELOG.md`: no line, a person using lumap notices nothing.
- ADR: none expected.
