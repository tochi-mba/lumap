---
id: look-fireworks-on-the-bar
title: New look: New Year fireworks that go off on the bar of the song
status: open
priority: 3
area: looks
files: [crates/lumap-sources/src/generator/library/mod.rs, crates/lumap-core/src/looks.rs]
depends: [look-midnight-over-the-shelf]
added: 2026-12-22
---
Split from looks-for-the-big-days (its part 2): New Year, fireworks that go off on the bar.

The look "Midnight over the shelf" (look-midnight-over-the-shelf) is written and draws rockets for New Year. It does NOT burst on the beat: its second reading took that out, because holding the look on the song's beats (`cycle`, song_lock.rs) slides its clock by as much as half a cycle within a beat and sets off several bursts at once. So once that look is in, what is left here is only the bar: a look is told `AudioPulse` (no count of beats or bars) and its own time, so it needs a way to be told when the next bar is due without its clock being cut. Say first whether that is worth it, or whether the midnight look is enough; if enough, delete this task and add "new year" to `crates/lumap-core/src/looks/occasions.rs` with that look.

Safety: no place may rise by a tenth of full light more than three times in any second, at any speed up to 10 and -10 and with any music; nothing pure white; it comes and goes eased; safe by how it is drawn, with no arm in `project/flashing.rs`. Bursts never fill the surface with white, and stay under three a second over a quarter of the picture whatever the song's tempo.

Done looks like: a burst's first light is within a tenth of a second of a bar in a test that plays a known tempo; the count of rises at speed 10 with a pulse that jumps on every picture; found by "new year" in the Library's search; a UI test puts it on a surface; its cost is stated.

## Docs & ADRs to update

- `docs/design/looks.md` or the page that lists the looks, then `cargo xtask docs`; the look's name in `docs/terms.json` and the counts of looks.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` (under 0.16.1). ADR: none expected.
