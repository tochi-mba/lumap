---
id: widget-on-the-door-handle
title: New widget: On the door handle, what to take today hangs from the real handle
status: open
priority: 3
area: library
files: [crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [room-effects-read-live-information]
added: 2026-12-15
---

Pitch: What you need to take today is hanging on your real door handle: an umbrella, a scarf, a
sun hat, drawn in light.

The moment: Someone reaches for the umbrella.

How it works: Up to three things hang from the handle, each at least 250 pixels tall, drawn as
flat bold shapes. An umbrella for likely rain, a coat and scarf under 5 degrees, a jacket under
14, a hat and dark glasses for strong sun. They swing by the real wind. Second thing: if it is
raining now, the umbrella drips on to the nearest ledge below. Nothing needed means an empty
hanger. No music or people needed. No scan: only the pin.

What a guest sees: An umbrella on your door that is not there, and they know what it means without
asking.

Where the information comes from: Open-Meteo, hourly `apparent_temperature`,
`precipitation_probability`, `uv_index` and `wind_speed_10m`, for the hours you choose. Or a typed
line: `coat, umbrella`.

Private: The town, never shown.

Missing or stale: A forecast older than six hours takes everything away, hanger too, so nothing on
the handle means "not known" and an empty hanger means "nothing needed".

Settings: *Hangs on* (a pin); *For* the next 12 hours or tomorrow, default next 12 hours; *I feel
the cold* -5 to +5 degrees, default 0; *Weather place*.

Built from: `widget/weather.rs`, `status/canvas.rs`, `Pin`, `WidgetKind`.

Hard part: Light cannot draw a dark coat. Draw everything in pale warm colours with a brighter 4
pixel outline, and tell things apart by shape alone, checked as silhouettes.

Done when: A table of twelve forecasts gives the expected things in a test; five people name each
shape from 4 m.

Size: small. Wow: 4

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
