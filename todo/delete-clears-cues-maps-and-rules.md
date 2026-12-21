---
id: delete-clears-cues-maps-and-rules
title: Deleting a wall, source or projector clears the cues, maps and rules that named it
status: open
priority: 1
area: core
files: [crates/lumap-session/src/state/objects.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21 while making delete reach the extra tables. The typed delete (state/objects.rs delete_selection, remove_viewpoint) only retains and prunes groups: cue values, MIDI and camera mappings and rules still name the deleted id, so a cue that captured /surface/<id>/... makes validate() report errors after the wall is deleted. Clear them in the same undo step, with a test that validate() is clean after each kind of delete.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
