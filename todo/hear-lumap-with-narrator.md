---
id: hear-lumap-with-narrator
title: Listen to lumap with Narrator on Windows
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/theme.rs, crates/lumap-app/src/editor/panels/shell.rs]
depends: []
added: 2026-12-15
---

The names of the controls reach the system's screen reader since 2026-12-15 (eframe's accesskit feature). Nobody has listened yet: start Narrator, Tab through the top bar, the go-live sheet and Settings, and check it says 'Go live, button'. Note what is read twice, not at all or in the wrong order, and check the editor's frame time with Narrator running. Regenerate docs/images with render_doc_screenshots too: grey and small text changed. Done: the list of what was wrong is fixed or on the list.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Who can do it:** a person (or an agent with the owner's Windows computer) with Narrator. It cannot be done in the Linux container: there is no screen reader to listen to. The accessibility tree the tests read is not proof of what Narrator says.

**Where it lives:** eframe is built with `accesskit` (Cargo.toml line 52). Names are given with `labelled_by` and `from_label` all over crates/lumap-app/src/editor/panels/; the top bar and the workspaces are in panels/shell.rs; the theme's greys and sizes in crates/lumap-app/src/theme.rs.

**What to listen for (the check list):**
- Each control says its name and what it is ("Go live, button"), and its state ("Blackout, on").
- Nothing is read twice; nothing interactive is silent; the order follows the screen, left to right and top to bottom.
- A sheet that opens is announced and takes the focus; Esc closes it and focus goes back where it was.
- A message that appears (a notice, an error) is spoken without the person looking for it.
- Sliders say their value with its unit; a greyed control says why it is greyed.
- Everything in the top bar, the go-live sheet and Settings can be reached and used with the keyboard alone.
- Frame time with Narrator running against without, read from the heartbeat.

**UI/UX:** the outcome is words only: each fault found is either fixed in this change (a missing `labelled_by`, a wrong order) or added to the list with the control's name and what Narrator said.

**Done looks like:** the list of what was heard, in the pull request, with the Windows and Narrator versions and the date; fixes with a UI test each that finds the control by its new name; docs/images regenerated with `render_doc_screenshots` and looked at; a line in the guide where Narrator is already named (docs/get-started/files.md, found by grep for "Narrator" in docs/).

**Split when taken:** 1. Listen and write the list. 2. Fix what is small. 3. Add the rest as tasks.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
