---
id: weather-source-licence
title: Decide where the weather comes from: the free service is not for commercial products
status: blocked
priority: 2
area: ambient
files: [crates/lumap-sources/src/widget/weather.rs, crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs]
depends: []
added: 2026-12-15
---
Waits for the owner. Since 2026-12-15 lumap is free for non-commercial use only, which fits the free
service much better. Left to settle: whoever buys a commercial licence needs a weather source that
allows it (their own Open-Meteo key, or MET Norway), and Open-Meteo may still count a company's free
program as commercial: one question to them settles it. Nothing here is legal advice.

What is wrong: **The free weather service is not for commercial products. Terms read, not a legal
opinion.**
- Open-Meteo's [terms](https://open-meteo.com/en/terms) limit the free service to non-commercial
  use and list commercial products as commercial. lumap is a company's product. Settle it before
  relying on it: a paid plan, or another source. [MET
  Norway](https://docs.api.met.no/doc/TermsOfService) gives data under CC BY 4.0 with credit, but
  wants the app named in each request, caching, and counts its limit over all installs together;
  its pages did not plainly say commercial use is allowed, so ask.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.

Where it lives (checked 2026-12-22): crates/lumap-sources/src/widget/weather.rs asks
`geocoding-api.open-meteo.com` for the place and `api.open-meteo.com` for the forecast, only
when the widget's box **Allow internet fetch (opt-in)** is ticked
(crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs; the consent is listed in
crates/lumap-session/src/consents.rs). The credit line "Weather data by Open-Meteo" asked for in
`room-effects-read-live-information` was not found by grep in crates/: it is not on screen yet.

The decision, for the owner, in plain words:
1. Ask Open-Meteo one question: "lumap is free for non-commercial use and made by a company. May
   it use your free service?" Their answer settles today's lumap.
2. For a paid commercial licence of lumap, choose: (a) the buyer types their own Open-Meteo key;
   (b) lumap uses MET Norway (needs the app named in each request, caching, and a yes from them
   on commercial use); (c) no weather in the commercial version.
Nothing here is legal advice. Things to-dos that wait on this: every widget that reads the
weather (`widget-rain-on-the-shelf`, `widget-on-the-door-handle`, `window-light-step-two` part
3).

What can be built now without the decision (small, one change): the credit. CC BY 4.0 asks for
it whatever the answer is.

UI/UX for that: in the weather widget's inspector, under the internet box, a small line "Weather
data by Open-Meteo" that is a link with an accessible name; the same line in the guide
(docs/design/widgets.md) and in the app's licences page if there is one. If the owner picks (a):
a field **Your weather key** in the same inspector, kept in the settings file and never in the
show file (a show is shared; a key is not), with "Leave empty to use the free service" and, on a
wrong key, "That key was refused. Check it on open-meteo.com." Nothing of this is ever drawn on
the wall.

Done looks like: the owner's two answers are written here or in docs/adr/; a UI test finds the
credit line by name when the internet box is ticked.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D11 (the weather source: Open-Meteo is non-commercial; it must be free for this use with at most a credit line; weather-source-licence holds the question).
