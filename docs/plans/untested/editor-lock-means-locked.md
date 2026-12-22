# editor-lock-means-locked: a locked surface keeps its shape, place and layer against every way in

## Files changed
`lumap-session/src/state/`: `lock.rs` (new: the one rule and its words), `lock_tests.rs` (new), `editor_ops.rs` (`set_warp`, `set_masks`, `set_param`), `command_bus.rs` (the lab's refused edit says that the lock is why; `control.rs` and `game_switch.rs` are as they were before, see the second reading), `objects.rs`, `selection.rs`, `objects_layout.rs`, `groups.rs`, `delete.rs`, `pad_pointer_state.rs`, `mod.rs`.
`lumap-session/src/`: `square.rs`, `outline_surface.rs`.
`lumap-app/src/editor/`: `handles.rs`, `handles/drag.rs`, `room_canvas.rs`, `canvas.rs`, `canvas_menu.rs`, `scan/align/mod.rs`, `lab/{act,editor_ops,glare}.rs`, `panels/steps/lock_ui.rs` (new), `panels/steps/{map_actions,map_inspector,mask_pin_menu,outliner,surface_masks,surface_precise,surface_shape,mod}.rs`, `lab/act_tests.rs`, `ui_tests/`.
`docs/design/align-lock-order.md`, `docs/design/canvas.md`, `CHANGELOG.md`. Regenerate the site pages: `cargo xtask docs`.

## Tests written (name, and the exact command that runs them)
`cargo nextest run -p lumap-session --all-features -E 'test(/state::lock::tests/)'`: Fill, each Align choice alone and for all, a Precise field, several moved together, cut-outs, Delete, each layer edit, a group, a cue with a fade, OSC, MIDI, the phone and a rule still move a locked surface, and so do Undo and Redo; the lab's refusal; several with a locked one; one undo step each.
`cargo nextest run -p lumap-app --all-features -E 'test(/handle_drag_tests/)'`: `a_locked_surface_lets_the_press_through_to_the_one_under_it`, `a_drag_and_an_arrow_key_on_a_locked_surface_say_that_it_is_locked`.
Changed because they pinned the fault: `show_tests` deleted a locked surface with the key; `act_tests` (`editor_ops_mutate_project_and_viewpoints`) bent one. `map_tests` now counts the word *Locked* on the row and on the card.
Also run: `test(/map_tests|canvas_tests|context_menu|canvas_menu|missing_tick|surface_inspector|multicam_map|groups|selection|square|glare|align|layout_tests|control/)`.

## To check by hand in the app
Lock the top one of two surfaces and drag through it. Hover *Fill the whole picture* and *Delete* on the locked one: the reason shows. Look at the padlock line on the card in a narrow window.

## To check on the real rig
With *Edit on the wall* on, drag through a locked surface in the projector's window.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)
- `lock_ui::unless_locked` puts the hover reason on the whole greyed block, as `borrow_colour_ui.rs` does; that the tooltip shows over a disabled button inside it is not seen.
- Crop, fit, content, pins and pasting a picture on it are not shape or place, so they stay free.
- A selection box on the canvas leaves locked surfaces out, as Ctrl+A does.
- A new group may still take in a locked surface (`create_group`), and packing it can change its layer; joining an existing group is refused.
- *Put the picture back* after a camera bump, a new scan's own matching and a thing being followed still move locked surfaces: they repair or play the show, they are not a hand.
- Moving text to a place keeps its own longer sentence about the lock.

## Left on the to-do
Nothing but the proof.

## Second reading 2026-12-22

The rule, from the lead: a lock is against a hand in the editor and never holds up a show. The guard in
`control.rs` broke it, so it is gone; `handle_control` is as it was before this to-do. The refusal is
now only in the editor's own edits: `set_param`, `set_warp`, `set_masks`, the layer, group, align and
delete functions.

Every caller of `Project::apply_patch`, and what a locked surface does there. "Shape" is
`/surface/<id>/corner/...`, "layer" is `/surface/<id>/z`; mesh points and cut-outs have no address and
change only through `set_warp` and `set_masks`. "The rest" is opacity, level, visible, crop, fit and
focus of the surface, and every `/source`, `/output` (blend, colour) and `/show` address.

| Caller | Who | Shape, layer: as written | Now | The rest | Right |
|---|---|---|---|---|---|
| `Editor::set_param` (`editor_ops.rs`) | inspector fields and switches, the lab and the companion outside a show | refused | refused | goes | yes: a hand |
| `handle_control` (`control.rs`) | OSC, MIDI, phone, rules, MCP, the assistant, camera zones, an inspector value during a show | **refused** | goes | goes | was wrong, now right |
| `apply_fade` (`music.rs`) | a cue and its fade, every frame | goes | goes | goes | yes |
| `put_cues_at` (`music.rs`) | seek and scrub | goes | goes | goes | yes |
| `Project::set_keyed` (`params.rs`) | Undo and Redo of a value | goes | goes | goes | yes: the undo list stays in step |
| `keep_live_values`, `bring_back_aside` (`undo_live.rs`) | live values kept across an Undo | goes | goes | goes | yes |
| `keep.rs` | live changes written into the saved file | goes | goes | goes | yes |
| `remix_cue` (`cue_edits.rs`), `companion/`, `snow_dome.rs`, `assistant_bus.rs` | a new look for a cue, a preview on a copy | goes | goes | goes | yes: no shape is touched |

Undo and Redo of a shape, a move of several and a whole-show step write the project directly, and
opening, migrating, recovering and adopting a show never call `apply_patch`: none is refused.

Before this fix a cue was not held up, but a rule, a MIDI fader and OSC were, in a show too.

Also fixed: `refusal_for` said "locked" of any refused message to a corner of a locked surface, a bad
number too; now only a refused edit says it. Moving or aligning several says how many locked ones
stayed, and so does cutting out glare.

Not changed, on the to-do: a new group may still take in a locked surface and change its layer; a group
with a locked member does not move at all, with the reason. The phone's own page has no way to bend a
surface; a custom message to `/surface/<id>/corner/...` goes through, by the rule.

A shape edit from *First light* and from a hand in the room (`live_hands.rs`) goes through `set_warp`,
so it is refused with the line.

Changed tests, old and new: `show_tests`: Delete took a locked copy; now it stays, L then Delete takes it (the to-do's rule). `act_tests`:
the lab bent a locked copy; now `align` is refused and the test unlocks it first (the rule). `map_tests`: one word *locked*; now
*Locked* twice, row and card (the rule: "in the tree and on its card"). `canvas_tests`: only its comment.

For the lane, first: `cargo nextest run -p lumap-session --all-features -E 'test(/state::lock::tests|state::selection|command_bus|groups/)'`,
then the app line above. Most likely to fail: `lock_tests.rs` `a_cue_and_its_fade_...` (the clock it
gives the cue), the array of closures as `fn` in `several_moved_or_aligned_...`, and the tooltip of
`lock_ui::unless_locked`.

## Last reading 2026-12-22

**READY.** Read only: nothing was built or run. No check of the lock is left on the way a live value
takes, and no way was found in which a lock stops a show.

How the code tells a hand from a message: by which function is called, never by a flag. `set_param`,
`set_warp` and `set_masks` ask `refuse_locked*`; `handle_control` does not. `execute_command`
chooses between `set_param` and `handle_control` by `env.actor` and `show_mode`. Nothing is set
before a call and cleared after it, so nothing can stay set.

Callers of `Project::apply_patch`, tests left out. Only `/surface/<id>/corner/...` and `/surface/<id>/z`
could be refused.

| Caller | Reached from | Asks about the lock |
|---|---|---|
| `dispatch_control` (`control.rs`), the value and its kin | `handle_control`, below | no |
| `apply_fade` (`music.rs`) | a cue, its fade, a follow-on | no |
| `put_cues_at` (`music.rs`) | seek and scrub | no |
| `set_keyed` (`params.rs`) | Undo and Redo of a value, and the first run of `set_param`'s own step | no (`set_param` asked before) |
| two in `undo_live.rs` | live values kept across an Undo | no |
| `keep.rs` | live changes kept in the file | no |
| `apply_remix_to_project_cue`'s preview (`cue_edits.rs`) | *Remix moment look* | no |
| `simulate` (`assistant_bus.rs`) | a preview, on a copy | no |

`companion.rs` and `lab/images/mod.rs` call another `apply_patch`, not the project's.

Callers of `handle_control` (never guarded): the command bus for OSC, MIDI, the phone, rules, MCP and
the assistant at any time, and for everyone during a show; `param_menu.rs` and `panels/mod.rs` (four
named faders during a show, no surface among them); camera zones (`camera_zones.rs`,
`live_camera.rs`); `master_fade.rs`, `wall_says.rs`, `resume.rs`, `control.rs` (master and blackout).

Callers of `set_param` (guarded, and refused whole during a show):

| Caller | A locked corner or layer |
|---|---|
| Inspector fields, switches, their right-click menu, the list's eye | refused, with the line (*Visible* is free) |
| The bus for the lab, outside a show | refused, and told why |
| The bus for the companion, outside a show | refused, and told why |
| The bus for `Actor::Person`: **a button on the wall that sets a value**, outside a show | refused; a rule's same action is not: on the to-do |
| Blackout, master, music, GO guard, sunset | no surface: never |

Outside a show MCP and the assistant are not refused, the lab and the companion are. By the lead's rule
all four should be. It is as it was before this to-do; on the to-do.

Every way a hand changes a locked surface:

| Way | Now |
|---|---|
| Drag of a corner, side, mesh point, cut-out or the whole on the canvas or in the projector's window | goes to what is under it; with nothing under it, refused with words |
| Drag of a corner in the room view | no handles are drawn: nothing, without words |
| Arrow keys | refused with words; several: the others move, and the line counts what stayed |
| Precise fields, *Fill the whole picture*, bend, patches, Align, Match source aspect | greyed with the reason, and refused with words |
| Fit to scan, snap to edges, square, *Align with the camera* | refused or skipped, with words |
| Cut-outs: add, move, turn, delete, a point | refused with words |
| Delete by key, button, menu; *Delete selected* | refused with words, or named as kept |
| Cut (Ctrl+X) | there is none |
| Paste | makes a new surface; no locked one changes |
| Up, Down, Front, Back, a drag in the list, *Move to group* | refused with words |
| Moving a group with a locked member | refused, naming the member (the lead: stays) |
| *New group from selection* (`create_group`) | **not refused**: may change its layer; on the to-do |
| Ungroup, *Remove from group*, rename | allowed: neither shape, place nor layer |
| A corner held with a hand in the room or a game controller | locked ones are not picked up, without words |
| Text put on a place | refused with its own words |
| *Delete projector* | takes its locked surfaces, after asking (in the guide) |
| *Put the picture back*, the redesign after a move, a new scan | **not refused**, without words; on the to-do now |

Tests: the cue test runs a two-second fade in show mode through `cue_go_id` and `tick_cues`; OSC, MIDI,
the phone and a rule go through `dispatch`, where their own readers hand the message over, outside a
show; Undo and Redo through `undo` and `redo`. A guard put back in `dispatch_control` fails the second, one
put into `apply_patch` fails all three. MIDI, OSC and rules are not tried during a show; it is the same function.

Changed: `outliner.rs`, `surface_row` is 104 lines since these to-dos, and clippy stops the build at
100: it has the `allow` other long functions have. Nothing else.

Most likely to fail in the first build: `lock_ui::unless_locked` round a closure that borrows `editor`
and `state` (`surface_shape.rs`); the array of closures in `lock_tests.rs`; the count of
*Locked* labels in `map_tests.rs`.
