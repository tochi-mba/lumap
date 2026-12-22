---
id: settings-in-extra-have-a-plan
title: A decision on which features' settings leave Project::extra, and in what order
status: open
priority: 3
area: session
files: [crates/lumap-core/src/project/mod.rs, crates/lumap-core/src/project/validate.rs, crates/lumap-core/src/project/migrate.rs, crates/lumap-core/src/project/rewrite_extra.rs, docs/adr/README.md]
depends: []
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** `Project::extra` is there to keep fields a newer lumap wrote. 20 of today's own settings also live in it under a string key, so they needed no schema change (the first review said 22):
- `lumap-core`: `custom_atmospheres`, `bedside_dock`, `borrow_colour`, `cast_rules`, `focus`, `last_light`, `rules_held`, `room_shortcuts`, `sketchpad`, `snow_dome`, `spatial_menu`, `wall_buttons`, `widget_control_prefs`.
- `lumap-session`: `hidden_strip_lights`, `show_av_sync_mode`, `surface_zones`, `soundboard_loops`.
- `lumap-sources`: `borrow_colour_sources`, `last_light_sources`, `solid_light`.
A 21st, `tool_stage_results`, is only renamed and tested; no code was found that writes it.

`validate.rs` never looks at `extra`, and `migrate.rs` only mentions it. Most readers turn a table of the wrong shape into the defaults without a word (`.ok()` and `unwrap_or_default()`, for example `focus.rs`, `cast_rules.rs`, `spatial_menu.rs`), and the next change writes over what was there. Renames and deletes do reach these tables, by hand, in `rewrite_extra.rs`: a new table that names a surface or a source is missed until somebody adds it there. ADRs 0003 and 0004 chose `extra` for two of them.

**What a person meets.** A setting typed wrongly in the show file, or saved by another version, is quietly back at its default, and nothing says so.

**Done looks like.** A record in `docs/adr/` (number 0018 if it is still free) with a table of the 21: becomes a real field, stays, or goes; and why. It says how a field moves without an old file losing it (a field of the same name at the top of the file may need no change to the file at all: check that against `#[serde(flatten)]` and write down what was found), whether `SCHEMA_VERSION` rises, what validation says about a table it cannot read, and the order. Settings kept per source or surface come first in value: as real fields the ordinary rename and delete reach them. Each move is then added to this list as a task of its own. `widget_control_prefs` is not moved: `menu-the-hidden-widget-buttons-setting-goes` removes it.

**How it is proved.** The table has a row for every key that a search for `extra` in `crates/` finds that day, and the tasks for the moves are on the list in the same change. No code changes.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: no.** This task is a document. Each move that comes out of it changes the project format: those are built and reviewed by someone else before landing, never written first.

## Docs & ADRs to update

- The new `docs/adr/` record, and `docs/adr/README.md` if it lists them.
- `CLAUDE.md`, Conventions: when a setting may be kept in `extra`, if the decision allows it at all.
- `CHANGELOG.md`: no line, a person using lumap notices nothing.

Note (2026-12-22, lane-text): 2026-12-22: the silent loss described here (a table that cannot be read becomes the defaults, and the next change writes over it) is its own to-do now, settings-lumap-cannot-read-are-kept, because it loses a person's saved settings today and this task is a document only. The decision here should build on the one way to read and write that it brings.
