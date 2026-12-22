---
id: docs-rewrite-get-started-and-reference
title: Get started and Reference pages: mend what a newcomer cannot follow and what no longer matches the app
status: open
priority: 3
area: docs
files: [docs/get-started/files.md, docs/get-started/top-bar.md, docs/get-started/wall-sim.md, docs/reference/osc.md, docs/reference/shortcuts.md, docs/reference/platforms.md, docs/reference/troubleshooting.md, docs/nav.json, crates/lumap-app/src/editor/panels/steps/osc_addresses.rs]
depends: []
added: 2026-12-15
---
From the keyword audit of 2026-12-15: every page of Get started and Reference, the three What's
new pages and troubleshooting, read in full. The other sections have their docs-rewrite-* tasks;
these pages had none.

What is wrong:
- `docs/get-started/files.md` opens with "Projects are TOML with a `schema_version`". A newcomer
  is lost in the first line. Say what a show file is and where it lies; the format belongs to
  `docs/reference/project-file.md`. It also says "The show inspector says which one is in use"
  about ffmpeg: the app says it in Settings > Video ("ffmpeg found (...): video plays.").
- `docs/get-started/files.md`, "Where ffmpeg comes from", never says what ffmpeg is.
- `docs/get-started/top-bar.md` lists the buttons of the output pill's menu by name only. Hold
  Wall, Push to Wall, Resume Live and Test Card need what they do and when
  (docs-links-1-explain-every-name has the sentences).
- `docs/get-started/wall-sim.md` leaves out thirteen of the window's choices
  (docs-names-missing-from-the-docs-1 lists them).
- `docs/reference/osc.md` says `/game/difficulty` is "How hard Room Breaker is"; it is for every
  built-in game. The text comes from
  `crates/lumap-app/src/editor/panels/steps/osc_addresses.rs`: change it there.
- `docs/reference/shortcuts.md`, built-in Game Mode: "Move paddle / ship" and "Launch ball /
  fire". No built-in game has a ship. Change it in the code the page is made from.
- `docs/reference/platforms.md` is a developers' page (a Proof column of test names) among the
  users' pages: move it to Developers in `docs/nav.json`, and leave one line in requirements.md.
- `docs/reference/troubleshooting.md`: the link text "Workspaces: the top bar" is an old name of
  the page ("The top bar").
- `docs/reference/whats-new/0-14.md` links to three places that do not tell what it promises:
  room-switch.md (the drift watch), music.md (looks that follow music from other apps),
  recording.md (more films of one show). The rewrite tasks of those pages carry the missing
  text; check each link at the end of this one.

What to do: mend the above, to `docs/STYLE.md`; rebuild with `cargo xtask docs`.

Done when: each point is gone; `cargo xtask check-docs` and `check-site-docs` pass; somebody who has
never used lumap can say after reading files.md what a show file is and how to get an older one
back.

Added 2026-12-22 (to-do review).

Checked: the Settings line is "ffmpeg found (...): video plays." in
`crates/lumap-app/src/editor/panels/settings.rs`. `docs-links-1-explain-every-name` and
`docs-names-missing-from-the-docs-1` are no longer on the list, so the sentences and the
thirteen choices they held must be read from the app again (the Wall Sim window is
`crates/lumap-app/src/editor/wall_sim.rs`; the output pill is `panels/output_pill.rs`).

UI/UX: two of the points change words a person reads in the app, not only in the guide: the
OSC line for `/game/difficulty` (`panels/steps/osc_addresses.rs`) and the Game Mode rows of
the shortcut list. Say "How hard the game is" and "Move" / "Start or fire" (check what the
games do), and keep the accessible names the tests click. The rest is for the reader: plain
first sentences, what ffmpeg is in one line ("the free program lumap uses to play films").

Size: one change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/files.md` -- already named in task; update behavior and examples to match final code.
  - `docs/get-started/top-bar.md` -- already named in task; update behavior and examples to match final code.
  - `docs/get-started/wall-sim.md` -- already named in task; update behavior and examples to match final code.
  - `docs/reference/osc.md` -- already named in task; update behavior and examples to match final code.
  - `docs/reference/shortcuts.md` -- already named in task; update behavior and examples to match final code.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-docs-rewrite-get-started-and-reference.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, lane-text): Second reading 2026-12-22 (crew 3's readers; read, not run): both points still stand, with their places. 'How hard Room Breaker is' is in panels/steps/osc_addresses.rs 470; the setting reaches every built-in game (`GameKind::build`, core arcade/games.rs 225 to 239), and docs/interactive/game-mode.md 24 already says so. The same mistake is in two comments, lumap-control web/types.rs 301 and web/roles.rs 13. 'Move paddle / ship' and 'Launch ball / fire' are in panels/widgets.rs 276 and 277, the list docs/reference/shortcuts.md 67 is made from. These two on-screen lines are a small change that can land before the rest of this task.
