---
id: icons-and-rows-are-drawn-or-go
title: Icons and rows no screen draws are drawn, or go
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/theme/icons.rs, crates/lumap-app/src/theme/primitives.rs, crates/lumap-app/src/theme/tests.rs]
depends: []
added: 2026-12-22
---
Nine icons in `theme/icons.rs` (Projector, Camera, Stop, Record, Settings, Error, Search, Plus, Refresh) and two widgets in `theme/primitives.rs` (`ListItem`, a list row, and `PropertyContent`, an inspector row) are used only by `theme/tests.rs`. They were kept on 2026-12-22 because other branches, not all of which could be seen, may use them. Two to-dos ask for icons and may take some: `danger-looks-like-danger-and-one-live-colour` (notices) and `widgets-are-easy-to-find-and-set` (one for each kind of widget).

**What to do.** Once the branches open on 2026-12-22 are merged, search for each name. Where a screen draws it, take away its `allow(dead_code)`. Where none does, delete it with its drawing and what only tests it (`Icon::ALL` and the last `Icon N` label in `theme/tests.rs` count the icons), or say in the reason which open to-do draws it.

**Done looks like.** No reason in `crates/` names this to-do, and `cargo clippy --workspace --all-targets --all-features -- -D warnings` is clean.

**UI/UX.** Nothing on screen changes.

## Docs & ADRs to update

- `CHANGELOG.md`: no line, a person using lumap notices nothing.
- ADR: none expected.
