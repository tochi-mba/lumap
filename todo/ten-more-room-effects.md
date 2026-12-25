---
id: ten-more-room-effects
title: Ten more room effects that use the real shape of the room
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
Asked for by the owner on 2026-12-21: ten new room effects, out of the ordinary, each built on what the scan knows of the real room (its edges, faces, depth, corners and things), not generic patterns. Each is reachable where the other room effects are, has its settings, tests and a line in the guide, and never draws along the border of the projector's picture (see beam-border-is-not-a-room-edge).

What a new session needs to know first: the ten effects are not named in this to-do. They exist
only on the local branch named in the hand-over note (`todo/ten-room-fx`, on the owner's
computer, not pushed) and in session notes that are not in the repository. Without that branch
this to-do cannot be acted on: ask the owner to push it, or to list the ten here.

Where it lives (checked 2026-12-22): the effects are the `RoomEffect` enum in
crates/lumap-core/src/project/camera.rs (Trace, Letters, ShadowFill, ShadowMonsters, Snow,
Bounce, MarbleRun, Topography, RoomArcs, Kintsugi, ShadowPortals, Waterfall, ShadowVines,
AcousticRipples, Fireflies and more); their drawing is in crates/lumap-vision/src/room_fx/ (with
the shared kit fx_kit.rs and light_kit.rs); their settings are `RoomTuning` in
crates/lumap-core/src/project/room_tuning.rs; their tiles are `Tile::Room` in
crates/lumap-app/src/editor/panels/steps/content.rs under the Library filter *Room FX*; the
Library's UI tests are crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs; the timing sheet is
crates/lumap-session/examples/room_fx_sheets.rs, which prints "ms a frame". The guide page is
docs/design/room-effects.md. `beam-border-is-not-a-room-edge` is no longer on the list (done).

For each of the ten, before it counts as done, write down here or in its own to-do:
- its name on the tile (two or three plain words) and its moving picture;
- what it looks like on a real bedroom wall with a door, a shelf and a lamp, and what it does
  with no scan (it must still draw something, or say "Scan the room first" on the tile);
- how it starts and ends (fades in and out, never a cut to black);
- what music and people do to it;
- its frame time from room_fx_sheets at 1920x1080: 8 ms a frame is the target, the worst frame
  and "19 in 20 under" printed in the change;
- safety: never more than 3 whole-picture flashes a second, never a full white picture, nothing
  bright aimed where a face is (the beam dimming still applies).

Done looks like: each effect has a unit test on a synthetic room (it draws on edges and faces,
not along the border of the projector's picture), a UI test in room_fx_tests.rs that puts it on
from its tile by name and finds its settings, a parameter address for each setting (so OSC, MIDI
and cues work), a line in docs/design/room-effects.md and one CHANGELOG entry.

UI/UX: found in Design, Library, *Room FX*, one tile each. One click puts it on the whole
projector, a second click takes it off; the tile shows that it is on by more than colour (the
word "On"). Settings are in the inspector with plain names and sensible defaults, sliders with
`labelled_by` names. No scan: the tile is still there and says what is missing with the button
that fixes it (*Scan the room*). During a live show an effect can be put on from a cue; the
Library must never put editor UI on the wall. Blackout hides it like everything else. If the phone
remote offers the other room effects, it offers these in the same place.

Split when taken: ten effects are ten changes. Land the shared kit first, then one effect per
change, best first, each with its sheet looked at by a person.

## Docs & ADRs to update

The room effects page of the guide and docs/design/library.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/ten-room-fx at 62c4d321 in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example wonder_film, features test-sandbox), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. The audits of the older effects are on todo/fx-edges 1ca67ab2, todo/fx-nature 34321f5d (plus an uncommitted room_stage.rs in its worktree), todo/fx-play a40feec1 and the shared kit on todo/fx-kit da67f17b; each needs lumap-session example room_fx_sheets (test-sandbox). Every effect that gains a big moment needs a sentence in crates/lumap-core/src/project/room_moment.rs.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
