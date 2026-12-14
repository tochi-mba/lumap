---
id: docs-fix-stale-facts
title: Fix what the site, README and manual say wrong today: five workspaces, 57 looks, five remote tabs, real shortcuts
status: open
priority: 1
area: docs
files: [site/index.html, site/docs.html, README.md, docs/manual.md, crates/lumap-app/src/editor/panels/widgets.rs, crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-core/src/looks.rs]
depends: []
added: 2026-12-14
---
From the docs review of 2026-12-14. The public pages contradict each other and the app. Each
item is a small text fix and none should wait for the docs restructure. Some are also named in
`overhaul-p9-docs-site-installer-sync`, which waits behind the whole perf chain; they are taken
here (a note on that task says so).

Why it matters: a reader who meets two numbers for the same thing on one page stops trusting
the rest, and a first-timer told to open "step 4, Show" cannot find it in an app whose top bar
says Rig, Design, Ambient, Interactive, Perform.

Fix each, checking it against the code named, not against another doc:

1. Workspaces. The app has five workspaces (`Workspace::ALL` in
   `crates/lumap-app/src/editor/panels/shell.rs`: Rig, Design, Ambient, Interactive, Perform;
   keys 1-5). The docs still describe four steps called Setup, Map, Content, Show:
   - `site/index.html`: the `#how` heading "Four steps from a cable to a living room", the hero
     figcaption "The four-step editor: Setup, Map, Content, Show", the four step cards
     ("01 SETUP" ... "04 SHOW") and their alt texts.
   - `site/docs.html`: "Quickstart & the Four-Step Editor", the list "1 Setup: / 2 Map: /
     3 Content: / 4 Show:", "4 Show -> Interactive -> Game Mode", "in Step 2", "in Step 4".
   - `README.md`: "Two-minute start" items 2 to 5 ("1 Setup." ... "4 Show."), "Step 3's Content
     Library", "Step 4".
   - `docs/manual.md`: "step 1, Setup", "step 2", "step 3, Library", "Step 4", "the Show step",
     mixed with the new names ("Perform, Control", "In Rig a projector's card").
   Name the workspace that holds each thing today. Do not guess: open the app, or read
   `crates/lumap-app/src/editor/panels/steps/`, to see where it lives. Design holds both
   mapping and content (`Workspace::done` uses `map_done() && content_done()`).
2. Look count. `LOOKS` in `crates/lumap-core/src/looks.rs` has 57 entries. `site/index.html`
   line 140 says "Forty-five built-in looks" two screens below a hero that says 57.
3. Phone remote tabs. The remote has five tabs (Show, Room, Companion, Game, Ask;
   `docs/manual.md` "Five tabs"). `site/index.html` says "4-tab" three times (lines 78, 132,
   211) and lists four; `site/docs.html` says it twice (lines 77, 383).
4. Blend gamma keys. `SHORTCUTS` in `crates/lumap-app/src/editor/panels/widgets.rs` says
   `Alt+[ / Alt+]`. The shortcuts table in `site/docs.html` and the Control table in
   `README.md` say `[` / `]`.
5. Shortcut tables. `site/docs.html` lists 8 keys and `docs/manual.md` section 10 lists 17;
   the app's own list has more (1-5 for the workspaces, M, F1, Ctrl+A, Alt+click, Tab,
   Ctrl+[ / Ctrl+], Shift+2). Copy the app's list in full, in its groups (Everywhere, Rig,
   Design, ...), into both. `docs-reference-from-code` later generates it; until then it must
   at least be true.
6. Broken paragraph. In `docs/manual.md`, "Aiming the camera." (near line 563) stops in the
   middle of a sentence at "the projection's outline"; the paragraph "How the scan checks
   itself." was pasted into it, and the sentence carries on near line 586 with "follows the
   camera as you move it". Put both paragraphs back whole, in that order.
7. The `.lumap.toml` example in `site/docs.html` ("Minimal .lumap.toml Structure") is reported
   not to pass `lumap validate` (`source = "Astrolabe vault"` names a look, not a source id).
   Replace it with a file that validates; `lumap validate` it before committing.
8. OSC lists. `README.md`, `site/index.html`, `site/docs.html` and `docs/manual.md` each list
   a different subset of addresses. Leave the subsets, but make sure every address written
   exists in `OSC_ADDRESSES` (`crates/lumap-app/src/editor/panels/steps/controllers.rs`) or in
   the parameter code, spelled the same.

Not in this task: new pictures (the step screenshots also show the old app; that is
`docs-screenshots-five-workspaces`), moving text between pages, new pages.

Done looks like:
- `grep -rni "four-step\|four steps\|forty-five\|4-tab" site README.md docs/manual.md` finds
  nothing, and no page names a step by number where the app shows a workspace by name.
- Every key in the two shortcut tables is in `SHORTCUTS`, and every key in `SHORTCUTS` is in
  both tables.
- The manual's camera section reads straight through.
- `python scripts/check_site.py` and `cargo xtask site` pass.
- The PR lists each claim changed with the file and line of code that proves the new value.

Note (2026-12-14, feat/lumap-2-overhaul-batch-7): 2026-12-14, PR 46 lead: the docs worker on PR 46 already fixed most of this (five workspaces in site/index.html, site/docs.html, README.md and docs/manual.md; 57 looks; the 5-tab remote; the pasted break in the manual; the site's invalid project snippet; Alt+[ and Alt+]), and cargo xtask check-docs now fails CI on a stale count. Before working on this, check each item against the tree and keep only what is still wrong.
