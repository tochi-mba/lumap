---
id: settings-lumap-cannot-read-are-kept
title: Settings in a show that lumap cannot read are said and kept, not replaced by the defaults
status: open
priority: 2
area: session
files: [crates/lumap-core/src/project/unknown.rs, crates/lumap-core/src/project/mod.rs, crates/lumap-core/src/focus.rs, crates/lumap-core/src/cast_rules.rs, crates/lumap-core/src/spatial_menu.rs, crates/lumap-core/src/borrow_colour.rs, crates/lumap-core/src/sketchpad.rs, crates/lumap-core/src/bedside_dock.rs, crates/lumap-core/src/last_light.rs, crates/lumap-core/src/ambient_snapshots.rs, crates/lumap-core/src/shortcuts.rs, crates/lumap-core/src/rules/held.rs, crates/lumap-session/src/state/soundboard.rs, crates/lumap-session/src/room/whole.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by a reader of the lints split; checked by reading the code then, nothing was run. `settings-in-extra-have-a-plan` decides where these settings should live one day and changes no code; this is the loss that happens until then.

**What is true today.** About 20 features keep their settings in a table under `Project::extra`. Most read it all or nothing: one value of the wrong kind, or one word this lumap does not know (a new choice saved by a newer lumap), and the whole table reads as the defaults, with nothing said. The next change writes the defaults and that one change over everything that was there. Readers that do this:
- `focus.rs` 22, `cast_rules.rs` 483, `spatial_menu.rs` 840 and 861, `borrow_colour.rs` 250, `sketchpad.rs` 648, `bedside_dock.rs` 267, `last_light.rs` 201 and `rules/held.rs` 779;
- lists, where one bad entry empties the list: `ambient_snapshots.rs` 205 (saved Atmospheres), `shortcuts.rs` 278 (room shortcuts), and `soundboard.rs` 287 in the session crate (sounds placed on surfaces);
- `room/whole.rs` 416 loses one source's entry, not the table.
A setting inside such a table that this lumap has no name for is passed over by all of them, and dropped the same way.
The warning for a file from a newer lumap does not help: `parts_lost` (`project/unknown.rs` 29) compares what a load and a save would keep, and an `extra` table passes through both untouched. It is lost later, by the first change to that feature.

**What a person meets.** A show from another computer with a newer lumap opens without a word. Their twelve saved Atmospheres are not in the list. They save one new one, press Save, and the twelve are gone from the file.

**Done looks like.** One way to read and write such a table, used by all of the above:
- absent: the defaults, as today;
- read: as today;
- there but not readable: what can be read is used (for a list, every good entry), the person is told once on opening, and the part that could not be read is not written over. A change to that feature either keeps the unread part beside it in the file or is refused with the reason; choose one, write down why, and use it everywhere.
A show that opens cleanly today is written byte for byte as it is today. `SCHEMA_VERSION` does not change.

**How it is proved.** For each table, a literal show file with one unknown word in it is opened the normal way, the feature is changed through the editor, the show is saved, and the file on disk still holds what was there. One test walks every key the features use, so a new one cannot be left out. The sentence is read in a UI test. Each must fail on today's code.

**UI/UX.** One line on opening, where the other repairs are said: "lumap could not read 2 of the 12 Atmospheres in this show. They are kept in the file. A newer lumap may have made them." It names the feature in the person's words, never a key or a line of TOML. Nothing on the wall. The text of a setting is not logged: some hold private things.

**Watch.** The same readers serve the file the room's ambient scene is kept in, not only the show file: cover both.

**Dangerous kind: yes** (the show file). Build it, run it, and have it read by somebody who did not write it before it lands.

## Docs & ADRs to update

- `docs/get-started/files.md` or `docs/reference/troubleshooting.md`: what the sentence means and what to do.
- `docs/reference/project-file.md`: what happens to a table lumap cannot read.
- `CLAUDE.md`, Conventions: settings kept in `extra` are read and written through the one way.
- `CHANGELOG.md` under Fixed, and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: the choice between keeping and refusing, beside or inside the record `settings-in-extra-have-a-plan` writes.
