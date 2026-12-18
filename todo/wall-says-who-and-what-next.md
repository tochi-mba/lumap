---
id: wall-says-who-and-what-next
title: The line about the wall also says who did it, since when and what comes next
status: open
priority: 2
area: ui
files: [crates/lumap-session/src/state/wall_says.rs, crates/lumap-session/src/state/stage.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-app/src/editor/panels/output_pill.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs]
depends: []
added: 2026-12-15
---

Split off wall-says-what-and-why, whose sentence (state/wall_says.rs) is on the canvas bar, the live console and the phone. Left: say who set a blackout or put the ambient scene up (a person, the phone, a controller, or the rule by its name; the command bus has the actor but not the rule's name, and the B key and OSC go past it), since when, and what comes next (the next part of the day, the ambient scene in N seconds, the next cue that follows by itself). Keep the last 20 changes of the wall with their reasons (stage.rs ModeSwitch keeps one and nobody reads it) and show them in the Output menu, so 'what happened at three?' has an answer. Then let the projector button, the unplugged bar and the Output menu take their words from the same function. A wrong reason is worse than none: leave it out when it is not known. Done: a test that a blackout by a rule names the rule, and one that walks every owner and finds who, since and next, or nothing.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/game-kit.md` -- stage.json / starter kit schemas and workflow.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-wall-says-who-and-what-next.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
