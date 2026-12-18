---
id: screens-friends-phone
title: Idea: a friend's phone or laptop on the wall, without a cable
status: open
priority: 3
area: media
files: [crates/lumap-app/src/editor/panels/steps/content.rs, docs/design/media.md, crates/lumap-sources/src/live_input/os.rs]
depends: []
added: 2026-12-15
---

An idea, not asked for. Somebody wants to show holiday photos. Windows can receive another screen
over Wi-Fi (Miracast) in its own optional app, *Wireless Display*
(https://support.microsoft.com/topic/5af9f371-c704-1c7f-8f0d-fa607551d09c). lumap then only has to
show that window.

What: in the picker, *A friend's phone or laptop*. If the app is there, **Start receiving** opens
it, lumap waits for its window and puts it on the chosen surface. If not: three numbered steps to
add it, with a button that opens Windows' settings page. lumap changes no setting itself.

Say plainly, before starting: "Works with Windows laptops and with phones that can cast to Miracast.
Not with an iPhone." Which Android makers leave it out must be checked first. A receiver for an
iPhone (AirPlay) would need another program and its own licence check: not part of this.

Edges:
- This laptop's Wi-Fi cannot do it: Windows says so in its app; say it in lumap too.
- The Wi-Fi may stutter meanwhile (a guess): warn when a camera is on Wi-Fi.
- The friend stops: the surface fades to black and gets its old look back after ten seconds.
- It starts covered, and **Take off** also closes the receiver.

Done when: tried once with a real phone and a real laptop, with the camera running, and the guide
says what worked.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/media.md` -- already named in task; update behavior and examples to match final code.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-screens-friends-phone.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
