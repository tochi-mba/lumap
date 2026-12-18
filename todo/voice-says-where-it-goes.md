---
id: voice-says-where-it-goes
title: Hold to talk says where the voice goes, and keeps it on the phone where the phone can
status: open
priority: 2
area: remote
files: []
depends: []
added: 2026-12-15
---

What is wrong: **"Hold to talk" does not say where the voice goes.** Page text seen in code; what
the browser does is from
[MDN](https://developer.mozilla.org/en-US/docs/Web/API/SpeechRecognition): some browsers send the
sound to a web service by default. lumap promises that nothing leaves unless the owner turned on
exactly that. *Fix*: ask the browser for on-device recognition (`processLocally`) where it has it,
else one sentence before the first use.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
