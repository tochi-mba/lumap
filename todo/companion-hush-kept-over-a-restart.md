---
id: companion-hush-kept-over-a-restart
title: A companion told to be quiet or to go away is still so after a restart
status: open
priority: 2
area: companion
files: [crates/lumap-core/src/companion/manners.rs, crates/lumap-session/src/state/notify.rs]
depends: []
added: 2026-12-22
---
Split out of focus-asks-for-how-long on 2026-12-22; checked against the code at 8f95c5cd by reading, nothing was run.

**Built, not written first.** It saves something new (docs/plans/untested/README.md).

**What is true today.** The companion's hush and *go away* live only in memory (`manners_store` in state/notify.rs:933), so a restart brings back a companion that was told to be quiet.

**Wanted.** A hush is kept over a restart until the time it was given for. *Go away* has no time (`hidden_until_called`, manners.rs:312): it is kept until somebody calls the companion back.

**Cautions.**
- `hush_until_secs` is on the session's clock, which starts again at a restart, and `hush_until_wall_mins` is minutes past midnight with no date: save a wall-clock time with its date.
- A hush whose end passed while lumap was closed does not come back.
- It belongs to this computer, not to a show that is sent. companion-you-choose-when-it-talks keeps its choice for the next start too: keep both in one place.

**Done looks like.** Session tests: a hush given before a restart still holds after it and ends on time; one that ended while lumap was closed is gone; a companion sent away stays away until it is called.

## Docs & ADRs to update

- `docs/interactive/companion.md`.
- `CHANGELOG.md`.
- ADR: none expected.
