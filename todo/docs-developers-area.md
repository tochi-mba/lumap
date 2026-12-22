---
id: docs-developers-area
title: A Developers area apart from the user docs: games, the companion SDK, control APIs, the lab, with every snippet tested
status: open
priority: 3
area: docs
files: [site/index.html, docs/developers/companion.md, docs/developers/game-kit.md, docs/rig/controllers.md, docs/developers/lab.md, docs/interactive/audience-view.md, README.md, examples/unity-starter/README.md, examples/atelier-room-game.lumap.toml]
depends: []
added: 2026-12-14
---
From the docs review of 2026-12-14.

What is wrong: two audiences are mixed on every page, and neither is served.
- Six of the nine sections of `site/docs.html` are for programmers (games, controllers,
  companion SDK, automations and APIs, CLI and TOML, and three of five troubleshooting
  entries). The page calls itself a "Developer & Operator Handbook".
- "05 Controllers" opens with "USB Report 0x05 & Bluetooth Report 0x11 padded with
  0xA2-seeded IEEE CRC-32". That is an implementation note, in the first sentence of a user
  guide.
- The landing page's feature cards say `source_quad`, `lumap.companion.v1`, `SafeMap`,
  `room_view`, "Sony HID" and "/lab REST" to someone who has not yet been told what the
  product does.
- For the developer the material is thin where it should be exact: the companion's HTTP
  routes are one table cell (`POST /api/companion/{move,say,card,mood,avatar,dead_zones,
  vision,surfaces}`) with no bodies, responses or errors; `docs/lab.md` is one page of 4,900
  words.
- The `.lumap.toml` example on `site/docs.html` is reported not to pass `lumap validate`.
What the others do: Resolume keeps a section called "Nerds" (OSC, Websocket API, REST API,
Expressions) apart from Workflow and Output; QLab has "Scripting & Automation" with an OSC
dictionary and an AppleScript dictionary.

Changes:
1. A Developers section in the docs tree with its own front page, "Build on lumap", and four
   quick starts, each under ten steps and ending with something visible:
   - Make a game for the room: play Room Breaker, export the Stage Kit, open the Unity
     starter, see your game on the wall.
   - Put a companion on the wall: the Python client and the Node client, move it and make it
     speak.
   - Drive lumap from another program: one OSC message, one HTTP request, one notification
     (`POST /api/notify`).
   - Script the rig: the lab, a screenshot and a camera photo.
2. Reference pages, exact and complete:
   - `stage.json` version 2: every field with its type, meaning and an example; the surface
     roles table; Vision OSC; the haptics and lightbar addresses; other engines (the Godot
     starter); the same-PC checklist; what only the real rig shows.
   - Companion: every route with method, path, body, response, errors, and which role's
     token may call it; the event stream; the vision feeds; SafeMap explained with a picture;
     MCP and its profiles.
   - Phone remote HTTP API and `/api/v1/events`.
   - The lab, split by group of endpoints.
   - The project file: every table and key of `.lumap.toml` with type and default.
3. Every snippet is checked in CI: TOML through `Project::from_toml` and `validate()`
   (`overhaul-p9-docs-site-installer-sync` plans an `xtask check-docs` for this; do it in one
   place and note it there), JSON parsed, Python and Node at least syntax-checked, shell
   commands run with `--help` or against the example projects where that is cheap.
4. Internals (report ids, CRC seeds, throttle rates) go under a "How it works" fold on the
   developer page they belong to, or stay in code comments.
5. The other direction: things a user does (use a controller as a room lamp, switch the
   companion on, play the built-in game) move to user pages under Ambient and Interactive
   (`docs-rewrite-ambient-interactive-pages`) with a link each way.
6. `site/index.html` keeps one band, "Build on lumap", that links here; the SDK detail leaves
   the landing page (`site-landing-plain-language`).

Done looks like:
- No user page names a crate, a report id, an endpoint or an SDK file.
- Each quick start was followed once from a clean machine or folder, as written (say so in
  the PR).
- The snippet check runs in `cargo xtask ci` and fails on a snippet that does not parse or
  validate; the example on the old page is fixed or gone.

Note (2026-12-15, doc-links): 2026-12-15, pages read in full: reference/platforms.md is a developers' page in the users' reference (a Proof column of test names); developers/lab.md still says Setup's, 'Map:' and Show's for the workspaces; 'Vision OSC' is a name on the game pages while reference/osc.md explains the same messages under 'What lumap sends to a game'; companion.md lists routes with no word on what they are for. Developers' words that no page explains (JSON, HTTP, SDK, URP, HDRP, webhook, token) have their sentences in docs-links-1-explain-every-name.

Added 2026-12-22 (to-do review).

Checked against the tree today: `docs/developers/` already exists with nine pages
(`companion-clients.md`, `companion.md`, `film-kit.md`, `game-kit.md`, `lab.md`, `logs.md`,
`mcp.md`, `touchdesigner.md`, `unity.md`), and `site/docs.html` is now made from
`docs/**/*.md` by `cargo xtask docs`. So change 1 is partly there: what is left is the front
page "Build on lumap", the four quick starts, the complete references and the snippet check.
`docs-manual-split-by-workspace` and `site-landing-plain-language` are no longer on the list.

UI/UX: the reader is a programmer. Each quick start ends with something they can see on a
wall or in the practice wall; every route has a copyable request and the answer it gives;
errors are listed with what to do next. Nothing in the app changes.

Split when taken (one change cannot finish this):
1. The snippet check in `cargo xtask ci` (TOML through `Project::from_toml`, JSON parsed),
   with the broken example fixed. First, so the rest is written against it.
2. "Build on lumap" and the four quick starts.
3. Companion reference: every route, the event stream, SafeMap, MCP.
4. `stage.json` and the game kit reference.
5. Phone remote HTTP API and the lab, split by group.
6. Internals folded away and the user parts moved out (with
   `docs-rewrite-ambient-interactive-pages`).

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/companion.md` -- already named in task; update behavior and examples to match final code.
  - `docs/developers/game-kit.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/controllers.md` -- already named in task; update behavior and examples to match final code.
  - `docs/developers/lab.md` -- already named in task; update behavior and examples to match final code.
  - `docs/interactive/audience-view.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 4: site/docs.html removed from files: it is generated from docs/**/*.md by cargo xtask docs; change the Markdown, never that HTML. The 'nine sections of site/docs.html' it describes was the hand-written page.
