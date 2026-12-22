# The Developers section: a front page, and the pages checked against the code

Words only. No code was changed, no cargo command was run, and no app was opened.

## Files changed

- `docs/developers/build-on-lumap.md`: new, the front page of the section.
- `docs/nav.json`: the front page first, then game kit, Unity, TouchDesigner, film kit, companion, clients,
  MCP, lab, logs, Shelf, platforms. No page left the section and no address changed.
- `docs/developers/`: lab, companion, companion-clients, mcp, unity corrected; game-kit in two places.
  film-kit and touchdesigner were read against the code and needed nothing. logs and shelf were left alone.
- `docs/ambient/notice-banner.md`: its link for `/api/notify` went to the lab page, which does not have it. It
  goes to the front page now.
- `CHANGELOG.md`: one line. `todo/`: nine new parts, and `docs-developers-area.md` cut to what is left.

The website was NOT made again: `site/docs.html`, `site/docs/`, `site/sitemap.xml` and
`docs/reference/glossary.md` (its "Used on" lists) are stale until `cargo xtask docs` is run.

## Tests written

None: these are pages. First delete this line from `docs/ordinary-names.txt`, or `check-site-docs` fails: no page
says it any more.

    Simple

(Line 1927, the whole line. `Simple thresholds`, the next line, stays.) Then run:

    cargo xtask docs
    cargo xtask check-site-docs
    cargo xtask check-docs
    cargo xtask check-em-dashes
    cargo xtask site
    python3 scripts/todo.py check

Expected once the site is made and that line is gone: all pass. Before `cargo xtask docs`, `check-site-docs` says
that pages are stale and that `site/docs/developers/build-on-lumap.html` is missing. A rough Python copy of the
label, name, link and term rules was run on this tree and found only the line above. It is not the gate.

The two examples of companion-clients.md were run with the client text cut out of `sdk.rs`, against a small
stand-in server that wants a token. The second reader changed both examples and ran them again: see below. That
was not lumap's own server.

## Every claim changed, and the code that proves the new one

Paths: `app` is `crates/lumap-app/src/editor`, `session` is `crates/lumap-session/src/state`, `web` is
`crates/lumap-control/src/web`, `core` is `crates/lumap-core/src`.

### lab.md

| Was | Is | Proof |
|---|---|---|
| `holder` is `idle`, `lab`, `operator`, `manual`; camera has `fresh`, `last_frame_age_ms` | the real holders, flags and camera fields | `app/lab/images/mod.rs:426` (`rig_status`) |
| vision pictures: edges, facets, shadow masks, spots | `camera`, `edges-`, `shadow-`, `spot`; the rest 404 | `app/lab/images/mod.rs:608` |
| not on the page | `/lab/vision/to_projector`, `/lab/vision/snap` | `app/lab/images/mod.rs:744` to `:810` |
| not on the page | `/lab/glare_check` | `app/lab/glare.rs:149` |
| not on the page | `/lab/ambient/lint` | `crates/lumap-control/src/lab/routes/vision.rs:115` |
| nothing on answers kept for a person | `/lab/ui` refuses them with 403; 409 while a phone's question is open | `app/lab/plugin.rs:50`, `app/lab/mod.rs:175`, `:907` |
| "Scan closer" | "Look closer" | `app/scan/closer/sheet.rs:12` |
| "Rescan" on the status bar | "Scan the room again" | `app/panels/status_bar.rs:347` |
| `scan_closer` is refused during a show | refused in show mode at all | `core/command/meta.rs:594`, `app/lab/act.rs:67` |
| `add_source`, `set_content` work without a word on live | out of show mode only | `app/lab/ambient.rs:146`, `:173` |
| Map, Setup, Show | Design, Rig, Interactive, Perform | `app/panels/shell.rs:40` |
| "Pick Surface" | "Pick a thing in the photo" | `app/panels/steps/map.rs:411` |
| "Rename surface" | the "Name" box in the inspector | `app/panels/widgets.rs:130` |
| "Open window", "Close window" | "Turn this projector on", "Turn this projector off" | `app/panels/steps/setup.rs:458` |
| "Room spots & backups" | the items of the "Mappings" menu | `app/panels/shell.rs:808` |
| "the surface menu" for the shared picture | the surface inspector's buttons | `app/panels/steps/surface_shape.rs:402` |
| 18 actions missing from the table | added | `crates/lumap-control/src/lab/actions.rs` |
| short list of what works live | the ambient actions, `lamp`, `notify`, `rule`, `companion`, `game`, three mapping actions added | `session/command_bus.rs:252` |

### companion.md, companion-clients.md, mcp.md

| Was | Is | Proof |
|---|---|---|
| no word on a token | every route needs one; 401 without | `web/mod.rs:343`, `web/batch7_routes.rs:52`, `web/roles.rs:267` |
| `ok` read as done | `ok` means handed over; a refusal comes later | `web/routes.rs:141`, `session/companion_rights.rs:258` |
| no `/tell`, no `/hush`; `/events` in three rows | both added; one row and one list of kinds | `web/routes.rs:313`, `:317`, `core/companion/mod.rs:492` |
| config keys without `avatar_rig`, `far_away`, `spatial_voice`, `mic` | added | `core/companion/mod.rs:228` |
| the four tabs are the card | the talk box and quick buttons first, the tabs under More | `app/panels/steps/companion_ui.rs:120` |
| chips such as "Hide the ambient room pieces" | the buttons that exist | `app/panels/steps/companion_tell_ui.rs:187` |
| the "Tell the companion" box | "Talk to" and its name | `app/panels/steps/companion_tell_ui.rs:62` |
| the copied set-up holds this computer's token | the key of the profile chosen | `app/panels/steps/companion_connect.rs:57` |
| `from` is always `lumap`; no `local` | `lumap`, `speech`, `phone`; `local` when lumap answered | `session/companion_tell.rs:51`, `:112` |
| nothing on how long an outside AI has | 15 seconds, then lumap answers | `session/companion_tell.rs:29`, `:858` |
| the vision and surface tools without the owner's rule | refused for an outside AI, as over HTTP | `core/companion/rights.rs` (`companion_command_right`) |
| `mcp_tools.json` holds every tool | the `companion` profile's tools | `session/companion_runtime_kit.rs:45` |
| the exported clients work as they are | they send no token; the page adds it | `core/companion/sdk.rs:75`, `:131`, `:151`, `:188` (no header is set) |
| `mcp-companion` without a key | `--token <key>`, or `LUMAP_REMOTE_TOKEN` | `crates/lumap-app/src/main.rs:241` |

### unity.md, game-kit.md

| Was | Is | Proof |
|---|---|---|
| the role comes from the ending of the name | from a word anywhere in it, in a fixed order | `core/game/mod.rs:322` |
| what fills the projector has the role `surface` | the role has nothing to do with size | `core/game/mod.rs:322`, `core/arcade/mod.rs:171` |
| "Fallback to Ambient" | "Fallback to Ambient when game closes" | `app/panels/steps/game.rs:572` |
| `unity/*.cs` in two rows | one row | - |
| the kit has the adaptive helpers for Unity and Godot | they are text in `lumap_core::game`; no exported file holds them | `core/game/fixtures.rs:197`, `:285`, `crates/lumap-session/src/stage_kit/packs.rs:152` |

## To check by hand in the app

- Open each page the front page's table names, and send its `curl` example with the remote on: a notice banner or
  an automation should hear it.
- Export the companion kit and follow companion-clients.md as written, in Python and in Node.
- On the companion's card: More, then the four tabs, then Developers. Are the names as companion.md says?

## To check on the real rig

- `/lab/glare_check` and `/lab/vision/snap` with a real scan: do the answers have the fields named?

## Least sure of

- That `/lab/ui` waits before its 409 while a phone's question is open: read from the guard, not tried.
- "Windows for the live picture" for TouchDesigner: Spout is Windows only; a Mac road was not looked for.
- The code comment on `recording`'s `name` in `actions.rs` disagrees with the page; the recorder's own file
  naming agrees with the page, so the page was left.

## Left on the to-do

`docs-developers-area` stays open until the gates have run. Its other parts are `docs-snippets-are-checked-in-ci`,
`companion-sdk-clients-send-the-token`, `docs-developer-quick-starts`, `docs-developer-reference-companion`,
`docs-developer-reference-stage-json`, `docs-developer-reference-remote-and-lab`, `docs-user-pages-free-of-internals`,
`site-front-page-opens-build-on-lumap` and `readme-and-examples-name-only-what-works`.

## Second reading

By an agent that did not write it, 2026-12-22. Words only again: no cargo command, no app. Paths as above.

### Checked, with where

- **Who can reach a door.** The lab binds `127.0.0.1` only (`crates/lumap-control/src/lab/server.rs:161`), with a new
  token for each server (`:167`). The phone remote binds every network (`web/intake.rs:192`, https in
  `web/tls/mod.rs:92`), and MCP is a route on it (`web/mcp_route.rs`). OSC starts on this computer
  (`app/mod.rs:394`; `osc_lan: false` in `crates/lumap-session/src/settings.rs`) and asks for no token. The remote is
  off at first (`remote_port: 0`) and comes back on if it was left on (`app/mod.rs:569`).
- **Tokens.** Header `Authorization: Bearer`, `X-Lumap-Token`, the cookie or `?token=` (`web/batch7_routes.rs:52` to
  `:81`). No token: 401 (`web/mod.rs:343`). An MCP key on another route: no role, so 401 (`web/batch7_routes.rs:108`).
  Other roles: 403 (`web/roles.rs:130`, `:267`), but a guest's `tell` passes for simple phrases (`:157`).
  `/api/notify` takes the room link (`runs_the_room`).
- **The bug is true.** No header is set in `core/companion/sdk.rs` at lines 75 to 80, 131, 151 to 158 and 188, and
  the guard is `web/mod.rs:343`.
- **The 18 actions.** The table was compared with the `Action` enum by a script: 74 actions, none missing, none
  made up, 18 of them new. No `cfg` gate but `test` modules in `lab/`, and no comment calls one internal. The four
  endpoints are in `crates/lumap-control/src/lab/routes/mod.rs` (`Endpoint::parse`), all `POST`.
- **"For a person only"** is true: `app/lab/plugin.rs:50`, `app/lab/mod.rs:906`; a phone's question holds `/lab/ui`
  (`app/lab/guard.rs:45`).
- **`recording`'s `name`:** the page is right (`app/record/app.rs:375` puts it in place of the show's name). The
  stale comment is now on `docs-developer-reference-remote-and-lab`, with two more.
- The other rows of the tables above, against the lines they name.

### Fixed

- **Both client examples gave the token away.** They added it to every web request of the whole script, so a script
  that also calls an AI service sent that service lumap's token, and the Node one replaced that service's own key.
  Now only requests to lumap carry it, and the examples use `127.0.0.1`. Run against two stand-in servers: every call
  to the first had the token, `view_png` too; the call to the second had none, or kept its own.
- **The wrong thing to copy.** "The part after `token=`" of a room link ends in `&role=room`
  (`session/control.rs`, `role_url_on`). The pages say what stands between the two.
- The front page asked for the full link; the room link is enough. It says now that the remote comes back on by
  itself, that plain `http` can be read on the network, and that webhooks come in there with their own secret.
- companion.md put `?token=` beside the headers as an equal, and was loose on 401 and 403. mcp.md says where the key
  is, and prefers `LUMAP_REMOTE_TOKEN`.
- `/lab/vision/snap` takes pixels of the scan's photo (`lumap-vision/src/outline.rs:127`), three points at least, and
  has `step`: the page said none of it.
- To-dos: file and line, `view_png`, and the danger marks on the token and CI ones; "Vision OSC" and the Godot
  starter, lost from the old to-do, are on the stage.json one. Five references in this sheet.

### Not decided

- The copied Cursor set-up puts the key in an address, and the Claude Desktop one on a command line
  (`crates/lumap-control/src/mcp_config.rs:179`, `:189`). Code, and already on
  `secrets-leave-the-show-file-and-the-rules-panel`. `lumap mcp-companion`'s own example on
  `docs/reference/cli.md` shows no key (`crates/lumap-app/src/cli_help.rs:83`), and works only with the variable.
- Nothing was tried against lumap's own server or in the app.

### What the gate will say

Before `cargo xtask docs`: stale pages, `site/docs/developers/build-on-lumap.html` missing, and
`docs/reference/glossary.md` and the sitemap stale. Then `docs/ordinary-names.txt:1927: "Simple" is on no page and no
screen now: delete it here` (`xtask/src/site_docs/names.rs`, `problems`). A second rough copy of the name, link, anchor
and title rules found nothing else. `todo.py check` and `check_site.py` pass.

Verdict: `ready for the lane`.
