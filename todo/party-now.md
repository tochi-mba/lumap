---
id: party-now
title: Party now: pick your songs or whatever is playing, and lumap does the rest
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/panels/steps/soundtrack.rs, crates/lumap-app/src/editor/frame_actions.rs, crates/lumap-app/src/editor/panels/golive.rs]
depends: []
added: 2026-12-15
---

The plan: Party now.

What: a button on the welcome page and in Perform. It asks one thing, where the music comes from:
**my songs** or **whatever is playing on this laptop**. Why: the show maker is the best thing in
lumap and takes ten clicks to reach. How: open the last mapped show or room; songs: `make_show` as
long as the music; other apps: turn on the outside-music switch that exists and make a 30 minute
show that starts again when it ends; open the windows; start the phone remote; show its code on
the wall for 20 seconds; run only the checks that stop a party (projector there, sound there,
files there), fix what can be fixed, then go live. Files: `panels/start.rs`,
`steps/soundtrack.rs`, `frame_actions.rs`, `panels/golive.rs`, `lumap-core/src/autoshow/`. Needs:
`wall-says-what-and-why` for the line; a looping show. Risk and fallback: listening takes long:
start with the first look at once and fade into the made show. Done when: a UI test goes from the
welcome page to a running made show in 3 clicks. Size: medium. Value 5. Sure 4.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
