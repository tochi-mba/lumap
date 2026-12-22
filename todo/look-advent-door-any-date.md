---
id: look-advent-door-any-date
title: Advent door counts to any date: a birthday or a wedding, typed in its settings
status: open
priority: 3
area: library
files: [crates/lumap-core/src/project/source_types.rs, crates/lumap-app/src/editor/panels/source_settings.rs]
depends: [look-advent-door]
added: 2026-12-22
---
The Advent door look (look-advent-door) counts to 24 December only. A generator source has no field for a date (speed, colour, audio_reactive, beats_per_cycle, dial, restart_token), so this needs an optional field with a serde default, its way to the drawing (Tuning in crates/lumap-sources/src/generator/helpers.rs), a labelled text field in the look's settings, and the drawing's day_of and its closing on the 25th counted from that date. The field reads 'Type a date like 24 December' when it cannot be read and keeps the old date; a date past this year counts to next year's and says so. Done when: with the date set to 10 June the look has 1, 15 and 24 shutters open on 18 May, 1 June and 10 June, across a year end too; a bad date typed in the UI keeps the old one and says why; an old show file loads and saves unchanged.

## Docs & ADRs to update

- User documentation pages: docs/design/looks.md, the Advent door line.
- UI copy, glossary: docs/terms.json, docs/ordinary-names.txt for the field's label.
- ADR: none expected.
- CHANGELOG.md and the What's new page of the version it lands in.
