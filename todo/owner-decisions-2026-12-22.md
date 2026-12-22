---
id: owner-decisions-2026-12-22
title: Fourteen decisions only the owner can make, that other to-dos wait on
status: open
priority: 1
area: app
files: []
depends: []
added: 2026-12-22
---
From the audit of the whole list for to-dos that disagree (docs/plans/todo-list-consistency-2026-12-22.md: 38 contradictions, 18 overlaps, 7 priority inversions, about 45 needs not declared, 12 stale, 50 too big; its 'Do' line under each is the cure, and whoever takes this task applies them and deletes that file's entries as they go). The decisions, each with the to-dos it holds up, are the table at the end of that file. In short: D1 may the projector light a face on purpose (eye patches always), and what the wall does when the guard camera is lost (8 %, 30 %, black). D2 who may start a recording: keys, phone, hands, OSC, the AI. D3 live keys: what M and R do, and whether Blackout silences the music. D4 the licence of the painted scene art (assets/scenes/SOURCES.md): keep and animate, or redraw in code. D5 the next version number (Cargo.toml says 0.16.0; the plan was 0.17.0) and where unreleased notes go; about 319 to-dos name whats-new/0-16.md. D6 the wall after a crash or a lost projector: black, frozen or a holding look; ask or come back live. D7 does the three-flashes limit bind built-in looks and the strobe, and may a venue lift it. D8 colours: is 'Signal plus live, never a third' still the rule (the theme has warning, danger, info). D9 may a helper program outside the no-unsafe rule ship (speech, vision networks, a face model). D10 names: 'Wall apps'; Co-Pilot, Assistant or companion; 'Room'. D11 the weather source (Open-Meteo is non-commercial). D12 is a program holding a Room token a person (may it end 'Friends are here'). D13 the 21 to-dos whose work is only on unpushed branches on the owner's PC: push them, or they will be started again from nothing. D14 linear light by default; Kinect wire or say not yet; the Python runtime keep or remove; code signing; the updater's host; a light theme for the docs. UI/UX: none; this is a list of questions. Done: each has the owner's answer written here and in the to-dos it holds up, and this file is deleted.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
