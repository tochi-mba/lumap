---
id: cast-allows-that-do-nothing-go
title: The allows for cast lints that are already off everywhere are deleted
status: open
priority: 3
area: xtask
files: [Cargo.toml, crates/lumap-sources/src, crates/lumap-core/src, crates/lumap-session/src, crates/lumap-app/src]
depends: []
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** `[workspace.lints.clippy]` in `Cargo.toml` (lines 103 to 106) sets `cast_precision_loss`, `cast_possible_truncation`, `cast_sign_loss` and `cast_possible_wrap` to "allow", and every crate has `[lints] workspace = true`. So an `#[allow(clippy::cast_...)]` on an item changes nothing. There are 191 such attributes in 75 files, naming the four lints 292 times (138, 96, 56 and 2 for truncation, sign loss, precision loss and wrap). 185 of them name only cast lints and go whole; 6 also name another lint and lose only the cast names. By crate: lumap-sources 104, lumap-core 33, lumap-session 29, lumap-app 24, lumap-vision 1.

**Why.** They read as if somebody weighed each cast. Nobody checks any.

**The choice, made here.** Delete them; do not turn the lints on everywhere. Production code has about 7,400 `as` casts to a number type, most of them pixel sums, and an allow on each would say no more than today. Where a wrong cast can hurt is `casts-checked-in-the-phone-server`.

**Done looks like.** A search for `clippy::cast_` in `*.rs` finds nothing except attributes that turn a cast lint on. `Cargo.toml` keeps its four lines, and the comment above them says that this is why no item needs its own allow. No other line of code changes.

**How it is proved.** The search above, and `cargo clippy --workspace --all-targets --all-features -- -D warnings` is clean, which shows no allow was needed.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: no.** The lint table's levels stay as they are. It touches 75 files, so take it when few branches are open, and build it before landing.

## Docs & ADRs to update

- `CHANGELOG.md`: no line, a person using lumap notices nothing.
- ADR: none expected.
