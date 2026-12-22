---
id: a-wall-minus-what-hangs-on-it
title: A wall is the wall minus the door, the frame and the switch
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/outline_surface.rs, crates/lumap-core/src/project/mod.rs, crates/lumap-core/src/project/groups.rs, crates/lumap-vision/src/align/surface.rs]
depends: [object-tree, one-solve-for-the-whole-room]
added: 2026-12-15
---
The plan: A wall is the wall minus what hangs on it.

What: Take the tree of things (wall, door, panel, handle) and turn it into surfaces that fit: each
parent gets a cut-out exactly where its children are.
Why: The faults listed at the end, and the brief's "nothing overlaps by accident". Rain on the
wall runs round the picture frame without anybody drawing it. Switch the frame off and it stays
dark, instead of being lit by the wall's picture.
How:
1. **Parent**: from stage six's object tree (`object-tree`). Until that exists, a plain test: B is
   inside A when 90 % of B's area in the camera's picture is in A's loop, and the parent is the
   smallest such A.
2. **Relation**: same plane (a panel), in front of it (a box before a wall, from the side of the
   depth step), or set back (a shelf's inside).
3. Children on the same plane share the parent's `H`. Their sides may join the parent's parallel
   families (`one-solve-for-the-whole-room`, rule a).
4. **Cut**: the child's loop, in projector px, goes into the parent as `Mask::hole`, in the
   parent's own 0 to 1 space. Same numbers as the child's own corners.
5. **Order**: the child gets the higher `z`. A thing with two or more faces becomes a
   `SurfaceGroup` named after it, so a door can be hidden or dimmed as one.
6. **Check**: fill all chosen faces into one count picture at projector size. Any pixel lit twice
   by faces that are not parent and child is an accident: cut the *farther* face, or the less sure
   one if they are on one plane.
7. A hole belongs to a face id, so switching a child off asks one thing: does the wall fill in, or
   stay dark? Default: an object in front stays dark, a flat panel fills in.
Files: new `crates/lumap-vision/src/room_model/cuts.rs`;
`crates/lumap-session/src/outline_surface.rs` (`cut_out` works for quads only today);
`crates/lumap-core/src/project/{mod,groups}.rs`: an optional `cut_by` list of surface ids beside
`masks`.
Needs: `one-solve-for-the-whole-room`, `one-model-of-the-room` (done), `cut-outs-sharp-as-the-projector` (done);
stage six's tree and names; which side of a step is nearer.
Risk and fallback: a shadow taken for a thing makes a hole in the wall. A child must have a plane
of its own, or edges on all sides that are not shadow edges. A child marked "guess" never cuts its
parent.
Done when: in the furnished bench room no pixel is lit twice, and under 0.2 % of the wall's
visible area is unlit apart from the margins. On the wall: light the wall white and the objects
off, and nothing in front of it is lit.
Size: medium. Value: 5. Sure: 4.

The faults:

- **No comparison between suggestions.** [code] Nothing removes doubles, checks overlap, or knows
  that a panel is in a door.
- **Neighbours do not share an edge.** [code] Every surface has its own four corners. Nothing
  links them, and `align/surface.rs` moves each alone, so a fix on one opens a gap to the next.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-session/src/outline_surface.rs`; the cut-out
a person can press today is `cut_out` in
`crates/lumap-app/src/editor/panels/steps/surface_masks.rs`; groups are `SurfaceGroup` in
`crates/lumap-core/src/project/groups.rs`; `room_model/cuts.rs` does not exist yet.
`one-model-of-the-room` and `cut-outs-sharp-as-the-projector` are no longer on the list.
`one-solve-for-the-whole-room` is named as needed and is not in `depends`.

Done looks like, added: a test opens a saved bench scan, makes the surfaces the way the app
does after a scan, renders with the software renderer and counts pixels lit twice (none) and
wall pixels unlit (under 0.2 %). A UI test hides a child and sees the wall's choice (fill in
or stay dark) do what it says in the picture. A show file with `cut_by` round-trips; an old
file without it opens the same (optional field, no schema bump; if it turns out to need one,
add the migration and its test).

UI/UX:
- Where: nothing to press for the normal case. After a scan the **Layers** list in Design
  shows the door inside the wall's row, indented, with the group's name.
- The one choice is on the child's row menu and in its inspector under **Masks & Pins**:
  "When this is hidden: *the wall fills in* / *it stays dark*". Default as in step 7. Say it
  in those words, not "hole" or "mask".
- A cut made by lumap is shown on the wall's **Masks & Pins** tab as "Cut out for: Door",
  with *Remove this cut*. Removing is one undo. Dragging the door moves its cut with it.
- Deleting a child asks nothing more than today and the wall fills in; one undo brings both
  back.
- Mistake: a shadow was taken for a thing and the wall has a dark patch. The patch's row
  says "lumap is not sure this is a thing" and offers *It is only a shadow: fill the wall
  in*.
- An overlap lumap cut by itself is said once after the scan: "Two surfaces overlapped;
  lumap trimmed the one further back." with *Show me* (selects it).
- In a show: nothing changes by itself; the cuts are part of the saved show.
- Rendering changes need the oracle and the shader changed together and a reviewer.
- Docs: `docs/rig/scan.md`, `docs/design/masks-and-pins.md`; CHANGELOG.

Split when taken: 1. parent and child from containment, shown in Layers; 2. the cut
(`cut_by`) in core, renderer and oracle; 3. the overlap check after a scan; 4. the
fill-in-or-stay-dark choice.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-a-wall-minus-what-hangs-on-it.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs one-solve-for-the-whole-room; added to depends.
