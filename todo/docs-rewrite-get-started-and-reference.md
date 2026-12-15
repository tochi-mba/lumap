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
