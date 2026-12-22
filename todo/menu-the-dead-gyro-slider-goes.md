---
id: menu-the-dead-gyro-slider-goes
title: The stored gyro_sensitivity of the menu on the wall, which nothing reads, is gone
status: open
priority: 3
area: ambient
files: [crates/lumap-core/src/spatial_menu.rs, crates/lumap-core/src/spatial_menu_tests.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22. The slider is gone (written, not yet proved); this is what is left.

**What is true today.** `SpatialMenuConfig::gyro_sensitivity` is still written into a show's `[spatial_menu]` and into `ambient-room.toml`. Nothing on screen sets it, and nothing reads it but its own default, its clamp in `sanitised` and one test. A show that holds a value other than 1.0 still counts as having its own menu settings (`is_empty`), so the room's are not taken in.

**Done looks like.** The field, its default, its clamp and its line in `spatial_menu_tests.rs` go. A file that still holds the value opens with no error and no warning. The show keeps `[spatial_menu]` as plain TOML in `Project::extra`, so the old value stays in the file until a menu setting is next changed, and `parts_lost` does not look inside it; `ambient-room.toml` drops it at its next save. No serde attribute refuses unknown fields there, so no migration should be needed: check it.

**Not written-first.** It changes what a show file holds, so it is built, tested and read by a second agent before it lands. The kittest `a_show_that_kept_a_gyro_sensitivity_opens_and_its_slider_is_gone` already opens such a file.

**Leave alone.** `sensitivity` of `GyroAudioConfig` (the pointer's sound) is another value and works.

## Docs & ADRs to update

- `docs/ordinary-names.txt`: *Gyro sensitivity* is on no screen now, but the 0.16 notes name it, so its line stays while they do.
- `CHANGELOG.md`: nothing more for a person to notice.
- ADR: none expected.

Note (2026-12-22, worktree-agent-a0c98613848341a41): Written 2026-12-22, not built or run: see docs/plans/untested/menu-the-dead-gyro-slider-goes.md
