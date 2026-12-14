---
id: docs-style-guide-glossary
title: A writing guide for docs pages, one word per thing, and a glossary page
status: open
priority: 2
area: docs
files: [docs/manual.md, README.md, site/docs.html, site/index.html, CONTRIBUTING.md]
depends: []
added: 2026-12-14
---
From the docs review of 2026-12-14.

What is wrong: the docs use several words for one thing, define none of them, and have no
agreed shape for a page, so every page is written differently.
- "output" and "projector" (the manual opens "An output is one projector", buttons say
  "+ projector", addresses say `/output/<id>`, the README says "Outputs are projectors").
- "step 4, Show", "Perform", "the Show step", "Show mode", "live", "LIVE LOCK", "Go live".
- "mask", "cut-out", "window", "shape"; "look", "generator", "scene", "pattern"; "source",
  "content", "media"; "spot", "mapping", "room mapping"; "scan", "room scan", "Quick Scan".
- Starter and Studio (the two interface modes, `UiMode` in
  `crates/lumap-session/src/settings.rs`) are never explained, though half the controls the
  manual describes only show in Studio.
- Jargon arrives undefined: homography, corner pin, Bezier mesh, linear light, blend gamma,
  SafeMap, Spout, OSC, Stage Kit, room view.
What the others do: MadMapper has "Glossary of Terms", Resolume has "Basic Vocabulary", QLab
states its conventions once on a page and keeps them (new terms, interface names and shortcuts
in bold; shortcuts written one way), Photoshop pages all have the same shape (one sentence of
purpose, then numbered steps of one action each).

Changes:
1. `docs/STYLE.md`, how to write a lumap docs page:
   - Four kinds of page and a template for each: tutorial (learn by doing one thing start to
     finish), how-to (one task), explanation (how something works and why), reference (tables
     to look things up). A page is one kind.
   - The how-to template: title that is the task ("Blend two projectors"); one sentence saying
     what you will have at the end; "Before you start" (what must already be true, with
     links); numbered steps, one action each, at most about nine; "You should see" with a
     picture; "If it goes wrong" linking to troubleshooting; "Related".
   - Words: write to "you"; short sentences; interface names in bold exactly as on screen;
     menu paths as `Menu > Help`; keys in backticks spelled as the app's cheat sheet spells
     them (`SHORTCUTS` in `crates/lumap-app/src/editor/panels/widgets.rs`); addresses and file
     names in backticks; British spelling as the manual has it (colour); ASCII punctuation.
   - Callouts and what each is for: Note, Tip, Warning (things that can hurt a show or a
     person: the strobe's seizure warning is today buried in a table cell), Studio only.
   - Pictures: at least one per screenful on user pages, from the named shots of
     `docs-screenshots-five-workspaces`; alt text says what the picture shows, not its file.
   - What does not belong on a user page: crate names, HID report ids, endpoint lists, timings
     of internals. Those go under a "How it works" fold or in the Developers area.
   - Length: a user page over about 1,200 words is two pages.
2. The word list, in the same file: the one user-facing word for each thing and the forms not
   to use in prose. Proposal to settle with the owner: "projector" in prose ("output" only in
   addresses and the project file, explained once); "workspace" for Rig, Design, Ambient,
   Interactive, Perform (never "step"); "surface"; "content" for what a surface shows
   ("source" only in the project file); "look"; "mask" with its two kinds "cut-out" and
   "window"; "cue"; "show mode" for the state and "Go live" for the button; "room spot".
3. `docs/glossary.md`: about fifty terms, each one or two plain sentences and a link to its
   page. At least: projector / output, display, workspace, Starter and Studio, surface, corner
   pin, Bezier mesh, warp, mask, cut-out, window, feather, pin, content / source, look,
   generator, widget, room effect, test pattern, edge blending, blend gamma, Stage view, Wall
   Sim, scan, careful scan, Whole room, room view, focus map, room spot, cue, fade, GO,
   follow-on, GO guard, master, blackout, show mode, LIVE LOCK, setlist, Ambient, piece, zone,
   day part, automation, presence, companion, SafeMap, Stage Kit, Spout, OSC, OSC feedback,
   MIDI learn, phone remote roles, the lab, `.lumap.toml`.
4. Apply the word list where it is a plain rename, in `README.md`, `site/index.html` and
   `site/docs.html`. Rewriting pages to the templates is the `docs-rewrite-*` tasks.
5. `CONTRIBUTING.md` points at `docs/STYLE.md` for anyone changing docs.

Done looks like:
- `docs/STYLE.md` and `docs/glossary.md` exist and are linked from the README's Documentation
  list (and from the docs tree once `docs-site-generator` has landed).
- Every term in the glossary is used in the docs with that meaning, and every word in the
  "do not use" column is gone from the README and the site outside code and addresses.
- A small check (a test or an `xtask` step) greps user docs for the banned forms, so a new
  page cannot bring "step 4" back.
