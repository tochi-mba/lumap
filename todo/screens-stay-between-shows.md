---
id: screens-stay-between-shows
title: Idea: a dashboard that stays on the wall between shows and comes back by itself
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/ambient.rs, crates/lumap-session/src/settings.rs, crates/lumap-session/src/startup_plan.rs, crates/lumap-app/src/editor/panels/steps/ambient_sections.rs]
depends: [screens-behind-the-picture]
added: 2026-12-15
---
An idea, not asked for. Train times by the door, the family calendar, the recipe over the worktop: a
web page that is simply there, as a clock is.

What: in Ambient, *Add to ambient* also offers this show's screens. For a web page the person may
tick **Come back by itself on this computer**. It is the only way round the rule that no capture
starts without a press, so it is kept in this computer's settings, not in the show, and says exactly
what it allows.

How: keep the address the person typed (never one read from a window), open it in the browser's own
app window (`msedge --app=<address>`) and take the window that this opened, so no other window can
be meant. Then it is an ordinary screen, parked behind the projector's picture
(screens-card-for-several) so that it keeps moving.

Edges:
- No internet or an error page: lumap cannot tell one page from another. It offers **Load again**
  and does nothing on its own.
- The page asks to sign in: it is the person's browser; lumap types nothing.
- The computer was locked: covered until somebody uncovers it, as always.
- The address may hold a secret key: show only the site's name, never log it or put it in a report.
- Night and quiet hours dim it like every other piece, and a white page is held to the cap that
  widgets have.

Done when: after a restart the page is back on its surface with no click, without the tick it is
not, and a show file sent to another computer opens nothing.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

*Add to ambient* is a button in `crates/lumap-app/src/editor/panels/steps/ambient_sections.rs`. A web page as a source has UI in `crates/lumap-app/src/editor/web_page_ui.rs` (tests `ui_tests/web_page_tests.rs`): read it first, part of this may exist. Per-computer settings: `crates/lumap-session/src/settings.rs`. What comes back after a restart: `docs/ambient/after-a-restart.md`. Starting a browser is platform code (`lumap-sources::live_input`).

## UI/UX (beyond what the task already words)

- The tick's words say exactly what it allows: "Come back by itself on this computer. After a restart lumap opens SITE NAME in its own window and shows it here, without asking." Off by default.
- Where to take it back: the same tick, and Ambient's list of what the room keeps running, with the site's name. Unticking closes the window lumap opened.
- After a restart the page comes back covered if the computer was locked, with "Covered since the computer was locked" and *Uncover*.
- Failure: "The page did not load." *Load again*. lumap does nothing on its own.
- The address is shown as the site's name only everywhere (card, log, report); the full address is visible only in its own field, which is the one place it was typed.
- Accessible names; keyboard reach. Quiet hours and night dim it. Blackout hides it. Never editor UI on the projector.
- Guide: `docs/ambient/after-a-restart.md` and `docs/design/screens.md`. CHANGELOG under Added. This starts a program without a press, so it needs a reviewer who did not write it.

## Done looks like

Tests with a fake launcher: with the tick, after a simulated restart the page is on its surface with no click; without it, nothing is opened; a show file opened on another computer opens nothing; the address never appears in the log (search the log in the test).

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-screens-stay-between-shows.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs screens-behind-the-picture; added to depends.
