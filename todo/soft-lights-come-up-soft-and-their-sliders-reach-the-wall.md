---
id: soft-lights-come-up-soft-and-their-sliders-reach-the-wall
title: A soft light comes up soft the first time, and Warmth and Soft edge reach the wall at once
status: open
priority: 1
area: looks
files: [crates/lumap-sources/src/source_set.rs, crates/lumap-sources/src/content_thread.rs, crates/lumap-sources/src/solid_soft.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the reader of the test fixers' changes, by reading, not run; older than those changes. (1) source_set.rs insert_configured configures only Last Light and Borrow a Colour, so a new White, Warm or Candle tile opens as its flat colour: plain, hard-edged and unwarmed. (2) content_thread.rs prepare_reload then stores the sync stamp, and SyncStamp has no solid_light in it, so the next sync returns early: as read, the tile STAYS flat until some later edit to a source, a surface or a projector. (3) For the same reason the Warmth and Soft edge sliders (shown in the content library under the Light filter; their code is in roomview.rs and content_drop.rs) reach the wall only after such an edit: a person drags a slider and nothing happens. (4) Opening a show caches the flat frame before the first sync, so the first frame or frames of a soft light can be flat. (5) source_set.rs sync_one: when one sync brings both a new colour and a first soft setting, the flat frame is cached before configure_project and a slow content thread could publish it. A flat frame of a light that should be soft is brighter at its edges than the real picture: on a wall with people that is a jump in light, so this is the light-and-people kind and is built and tested by its own builder, then read by someone else. Done looks like: every Solid that is not plain is configured where it is inserted; solid_light is part of the sync stamp; the project is configured before anything is drawn or cached; a new soft tile's very first frame on the wall is its soft picture; a drag of Warmth or Soft edge changes the wall within a frame or two with no other edit; the existing test a_new_colour_never_flashes_flat_while_the_content_thread_draws no longer calls sync and poll_now before it starts the content thread (today that order hides fault 1 and 2), and a new test adds a soft tile with the content thread already running and looks at every frame until the soft picture is there. UI/UX: nothing new on screen; the sliders simply do what they say.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
