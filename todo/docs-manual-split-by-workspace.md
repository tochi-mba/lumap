---
id: docs-manual-split-by-workspace
title: Split the manual into a tree that follows the app: Get started, the five workspaces, Reference, Developers
status: open
priority: 2
area: docs
files: [docs/manual.md, docs/ambient.md, docs/automations.md, docs/presence.md, docs/recording.md, docs/room-effects.md, docs/controllers.md, docs/companion.md, docs/game-dev-kit.md, docs/audience-view.md, docs/lab.md, README.md, CLAUDE.md, installer/build.ps1, installer/smoke-test.ps1, site/index.html, crates/lumap-app/src/editor/panels/shell.rs]
depends: [docs-site-generator, docs-style-guide-glossary]
added: 2026-12-14
---
From the docs review of 2026-12-14.

What is wrong: `docs/manual.md` is one page of 824 lines, numbered 1 to 10 by kind of object
(Outputs, Surfaces, Sources, Blending, Cues, Show mode, Settings, The camera, The lab,
Keyboard), while the app is five workspaces (Rig, Design, Ambient, Interactive, Perform). A
reader looking at Rig has to know that the camera is "section 8", blending "section 4" and
saved room spots a sub-heading of blending. Things with no natural section are bullets under
"Show mode" (AI Companion, Co-Pilot, MCP, Automations, the frame rate warning).
What the others do: MadMapper's tree follows its interface ("2. The Interface", "3. Media",
"4. Surfaces", "6. Outputs", "10. Timelines", "11. Live Performance & Control") so you can find
the panel you are looking at; QLab puts "Fundamentals" before the features and reference
after; Photoshop gives every task its own page.

The tree (this becomes `docs/nav.json`; one Markdown file per page under folders of the same
names):
- Get started: What lumap is (plain words, one picture of the five workspaces); Install;
  Your first show (`docs-first-show-tutorial`); The window (top bar, workspaces, tree, canvas,
  inspector, status bar, command palette, right-click menus, Starter and Studio); Files (the
  `.lumap.toml`, media paths, autosave and recovery, `settings.toml`, updates).
- Rig: Projectors and displays; Stage view; Colour; Edge blending; Test patterns; The camera
  (choose, aim, turn, a phone as the camera); Scan the room (and in daylight, watching a scan,
  what it found, how it checks itself); Check alignment and re-align; Room spots; Controllers
  (locate, roles).
- Design: Surfaces; Corner pin; Bezier mesh; Masks and pins; Align, lock and order; The
  canvas; Whole room and mapping with the wall; Focus map and room optics; The content
  library; Images, video and sequences; Looks; Room effects; Design on the room; The camera
  as content; Spout.
- Ambient: `ambient.md` split into its parts (the room switch, atmospheres, pieces, zones,
  day parts, sound, room lamp); Automations; Presence and the manual override; Keep the room
  running after a restart; Power and energy saver.
- Interactive: Phone remote (start it, who the link is for, which network, the tabs); AI
  Companion (using it; the SDK is under Developers); Game Mode and Room Breaker; Zones and
  gestures; Co-Pilot; Audience view.
- Perform: Cues; A list that runs itself; Music; The show maker; Keyboard, OSC and MIDI;
  Go live and show mode; Setlists; Record the show; When something fails mid-show.
- Reference: Keyboard shortcuts; OSC addresses; Command line; The project file; Platforms;
  Glossary; Troubleshooting; System requirements; What's new.
- Developers: see `docs-developers-area`.

Rules for this task:
1. It moves text; it does not rewrite it. The four `docs-rewrite-*` tasks do that, each
   depending on this one. Add only an `h1` and a one-sentence lead per page.
2. File each thing under the workspace it is in today. Check in the app or in the code
   (`crates/lumap-app/src/editor/panels/steps/`, `Workspace` in `shell.rs`, and the command
   palette's table, which names a workspace for each action) instead of trusting the manual's
   "step N".
3. `docs/manual.md` stays as a short index: each old section heading keeps its anchor and
   links to the page that now holds it, so links to `manual.md#...` in the README, in other
   guides, on the site and in the wild still lead somewhere.
4. Update every link to the manual or to a section of it: `README.md`, `CLAUDE.md`,
   `docs/ambient.md`, `docs/recording.md`, `docs/room-effects.md`, `site/index.html`, the
   skills under `.claude/skills/`, and the open tasks that name `docs/manual.md` in `files`.
5. The installer copies only `docs\manual.md` into the payload (`installer/build.ps1`) and
   `installer/smoke-test.ps1` looks for it: copy the whole user docs set and fix the smoke
   test (`overhaul-p9-docs-site-installer-sync` asks for the same; note there that it is done
   here).

Done looks like:
- The manifest matches the tree; no user page is over about 1,200 words except reference.
- Nothing was lost: the PR shows a before and after count of sentences (a throwaway script
  that sorts the sentences of the old manual and of the new pages and diffs them).
- `grep -rn "manual.md" --include=*.md --include=*.html --include=*.ps1 .` shows only links
  that resolve; `cargo xtask ci` and the installer smoke test pass.
