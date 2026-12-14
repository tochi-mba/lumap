---
id: audit-widgets-status-typography-polish
title: Audit polish, what is left -- status/now-playing micro-text, clock faces, HUD font, surface flash
status: open
priority: 3
area: ambient
files: [crates/lumap-sources/src/timepiece/mod.rs, crates/lumap-sources/src/timepiece/modern.rs, crates/lumap-sources/src/status/mod.rs, crates/lumap-sources/src/status/orb.rs, crates/lumap-sources/src/now_playing/mod.rs, crates/lumap-sources/src/now_playing/render.rs, crates/lumap-sources/src/widget/draw.rs]
depends: []
added: 2026-12-13
---
Done already: the eight wall widgets (real countdown, moon carved to its phase with sunrise and
sunset, Pomodoro with breaks/pause/reset, crossfading photo frame, daily quote, to-do ticks,
typed weather, fitted text, wide shape, hairline styles), style packs and room light that
never draw plates or lift fringes, the Arc-keeping restyle memo in `SourceSet`, full Letters
glyphs, the toast/countdown/identify fixes, black companion plates, phone/OSC notifications on
the wall banner and the "Send test notification" button.

Still to do:
- `DeviceStatus` and `NowPlaying` micro-text overflows or collides at wide ratios: fit it with
  `lumap_sources::widget::layout` (`fit_line`, `fit_text`); give `NowPlaying` a proportional
  layout and an art cache key that cannot collide.
- Clock: centre the hours on 12-hour faces, a wide `Pulse` face, and honour
  `drop_fine_detail` on the faces other than Analog.
- A proportional, room-readable HUD font in `arcade/render.rs`.
- A real surface flash for `RuleAction::FlashSurface`.
- `NoticeGlow` timing in step with `Notifications` (may belong to
  `overhaul-p5-unified-notices-widgets`).
- Phone remote: a Message board box on the page (the generic param route can already set
  `/source/<id>/text`).
- Moon & sun: read the show's ambient `SunLocation` instead of the time-zone estimate.
- Weather: an actual fetch when `allow_internet` is on (today it shows what was typed).
