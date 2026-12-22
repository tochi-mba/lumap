---
id: docs-screenshots-five-workspaces
title: Docs screenshots show the app as it is: five workspaces, a table of named shots, numbered callouts
status: open
priority: 2
area: docs
files: [crates/lumap-app/src/editor/ui_tests/mod.rs, site/index.html, README.md, CLAUDE.md, docs/images/steps/setup.png, docs/images/steps/map.png, docs/images/steps/content.png, docs/images/steps/show.png]
depends: []
added: 2026-12-14
---
From the docs review of 2026-12-14.

What is wrong:
- The pictures on the site are of an app that no longer exists. `render_doc_screenshots`
  (`crates/lumap-app/src/editor/ui_tests/mod.rs`) writes one picture per workspace, named by
  its label (`steps/rig.png`, `design.png`, `ambient.png`, `interactive.png`, `perform.png`),
  plus `golive.png`, `editor.png` and `welcome.png`. The repository still holds
  `docs/images/steps/setup.png`, `map.png`, `content.png` and `show.png` from the old
  four-step editor, the same four are copied by hand to `site/images/steps/`, and
  `site/index.html` shows them with alt texts that describe the old layout.
- The docs themselves have no pictures at all: `site/docs.html` has one SVG diagram and no
  screenshot, and none of the 13 Markdown guides in `docs/` contains an image. Photoshop,
  MadMapper, Resolume and Blender put a screenshot on nearly every page, Blender as the first
  thing on the page.
- `site/images/` is a hand copy of `docs/images/`, so the two can differ without anyone
  noticing (`welcome.png` and `steps/golive.png` are not on the site at all).

Changes:
1. Rerun the test on DX12 (`WGPU_BACKEND=dx12 cargo test -p lumap-app -- --ignored
   render_doc_screenshots`), commit the five workspace pictures, delete the four old ones in
   both folders, and point `site/index.html` and `README.md` at the new names with alt text
   that says what is on screen now.
2. Make the copy checked: either the test writes both folders, or a check (in
   `scripts/check_site.py` or `cargo xtask site`) fails when a file under `site/images/` differs
   from the file of the same path under `docs/images/`.
3. Turn the test into a table of named shots that docs pages can ask for. A shot is: a name,
   the project to open (the demo, or an empty show), the workspace, the selection and panel
   state to set, an optional crop to one widget found by its accessible label, and optional
   numbered callouts drawn at widgets found by label (the harness's `query_by_label` gives the
   rectangle; draw a signal-coloured numbered disc beside it, never a third colour). Output
   `docs/images/shots/<name>.png`, copied to the site by the same rule as item 2.
4. First shots, enough for `docs-first-show-tutorial` and a picture on each workspace's
   overview page: the welcome screen; each of the five workspaces; the go-live check; the
   command palette open with a query typed; the shortcut list; a projector's card in Rig with
   edge blending open; Stage view with two overlapping projectors; a surface selected with its
   four corner handles; the same surface as a Bezier mesh; a mask being edited; the content
   library with looks; a cue list with one cue live; the Music card; the MIDI card; the OSC
   card; the phone remote card with its QR code; the Ambient panel; an Automations card; the
   live console under LIVE LOCK with callouts on GO, Back, Stop all, Panic blackout and Master.
5. A check that every image a doc page or the site names exists and that every shot in the
   table is used somewhere (an unused shot is a stale one).
6. `CLAUDE.md` (the `theme.rs` bullet that says to rerun the ignored test) names the shot
   table and where shots go.

Things to decide while doing it: whether shots are rendered at 2x for sharp text (file size
against clarity; keep each PNG small, the site is served from Pages); whether the scan sheet
can be shown without a camera (if the harness cannot, leave a note in the tutorial task rather
than faking a picture).

Done looks like:
- No file named setup, map, content or show under `docs/images/steps` or `site/images/steps`.
- `site/index.html` shows the five workspaces as the app draws them today.
- The ignored test writes every shot in the table; a renamed widget label makes it fail with
  the shot's name.
- `cargo xtask site` fails when a site image differs from its `docs/images` twin or a named
  image is missing.

Note (2026-12-15, docs-site): The What's new pages (docs/reference/whats-new/*.md) were written without pictures: each change should get one when the named shots exist. A picture in a page goes in as plain Markdown and cargo xtask docs copies it to site/images.

Note (2026-12-15, app-ui): From app-ui, 2026-12-15: the start page, the recovery dialog, the Recording card (a Record shows choice instead of a tick) and the scan results (See them in Design) look different now, and scrolling panels are up to 10 px narrower since their scroll bars take room of their own (theme::scroll_style); floating-scroll-bars-eat-clicks was closed leaving its picture rerun to this task.

Note (2026-12-15, doc-links): 2026-12-15: read in full, none of the 91 docs pages has a picture. Where one is missed most: rig/scan.md (the result), design/corner-pin.md, design/bezier-mesh.md and design/masks-and-pins.md (what it does to a picture), ambient/room-lamp.md (the four Controller Lamp tiles and the Light Bridge), rig/edge-blending.md (a seam before and after), get-started/top-bar.md (the output pill open), perform/console.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/images/steps/setup.png` -- already named in task; update behavior and examples to match final code.
  - `docs/images/steps/map.png` -- already named in task; update behavior and examples to match final code.
  - `docs/images/steps/content.png` -- already named in task; update behavior and examples to match final code.
  - `docs/images/steps/show.png` -- already named in task; update behavior and examples to match final code.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, lumap-todos): 2026-12-22: the site's front page was rewritten and no longer shows the old steps pictures. Left: new pictures of the five workspaces, welcome.png (it says a scan takes 20 seconds) and docs/images/looks (hearts, windows).

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U4: art-clock-thumbnails-and-content-presets was folded in here: when the screenshots are rerun, at least one shows an art clock tile or an art clock on the wall (docs/images/steps/library-widgets.png). Item 2 of overhaul-p9-docs-site-installer-sync is the same run.

Note (2026-12-22, worktree-agent-aa0b0ad8e170f1f7f): 2026-12-22: docs/get-started/first-show.md is written without pictures and wants seven, one after each 'You should see': the one-projector demo in Design; the output panel open with LIVE:; a corner being dragged; the Library with Best looks and Northern lights on the canvas; three moment cards in Perform; the go-live check with every line ready; show mode with LIVE LOCK. docs/get-started/first-light.md wants its pages Light, Look and Pick.
