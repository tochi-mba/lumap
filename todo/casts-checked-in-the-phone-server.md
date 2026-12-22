---
id: casts-checked-in-the-phone-server
title: A number from the network that does not fit is caught where the phone server reads it
status: open
priority: 3
area: xtask
files: [crates/lumap-control/src/lib.rs, Cargo.toml]
depends: []
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** The four cast lints are off for the whole workspace (`Cargo.toml` lines 103 to 106), so no cast is checked anywhere. In code that draws, that is a fair choice. `lumap-control` is different: it reads numbers sent by phones, OSC and web hooks, where `as` quietly cuts a number that is too big. It has about 45 `as` casts to a number type in production code and not one allow for a cast lint, so it is the cheapest crate to check.

**What to do.** Turn on `cast_possible_truncation`, `cast_sign_loss` and `cast_possible_wrap` for this crate only, with a `#![warn(...)]` in its `lib.rs` (an attribute in the source wins over the workspace table; `-D warnings` then makes it a failure). Leave `cast_precision_loss` off. Go through what it reports: use `try_from`, `from` or a clamp where the number comes from outside; where the cast cannot go wrong, `#[expect(clippy::..., reason = "...")]` with the real reason.

**Done looks like.** Clippy checks casts in lumap-control, every exception has a reason, and each cast on a number from outside that could be cut now refuses or clamps it. Name in the pull request every place where behaviour changed.

**How it is proved.** `cargo clippy -p lumap-control --all-targets --all-features -- -D warnings` is clean, and fails when a bare `x as u8` is added (try it, say so, take it out). A test sends each changed way in a number that is too big and one below zero, through the real route.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: yes.** This changes what `cargo xtask ci` refuses. It is never written first: build it, run the whole gate, and have it reviewed by someone who did not write it before it lands.

## Docs & ADRs to update

- `CLAUDE.md`, Conventions: one line saying casts are checked in lumap-control.
- `CHANGELOG.md` only if a number that was wrongly accepted is now refused.
- ADR: none expected.
