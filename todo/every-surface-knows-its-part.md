---
id: every-surface-knows-its-part
title: Every surface knows its part: stage, star, chorus, line, spark, reading place or keep dark
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/room_features/mod.rs, crates/lumap-core/src/autoshow/mod.rs, crates/lumap-session/src/state/music.rs]
depends: []
added: 2026-12-15
---
Shared groundwork. The show maker, the ambient designer, the one-button room show and the
library's suggestions all have to know what a surface is good for, and each audit invented its own
answer. Build one card for each surface (size, shape, flat or broken, where it is sharp, how much
light it gives back, ledges, clutter, hidden or not, its name) and one function that casts it,
then let each caller use it. 'Reading' (sharp, wide, high enough for words) and 'Keep dark' come
from the ambient audit.

The plan: Every object has a part to play.

**What.** The door, the frame, the box and the ledge are cast in roles, and light travels between
them.
**Why the user would notice.** The show could only be in their room.
**How.** Cast each surface once from what lumap already has: its name and nicknames, its shape and
size, its place from left to right, the scan's ledges, lips and corners (`room_features.rs`), out
of focus or dark (`scan/surface`). Roles: **Stage** (the big wall), **Star** (the most distinct
named thing, or a door), **Chorus** (two or more of like size), **Line** (ledges and long edges),
**Spark** (small and sharp), **Keep dark** (clutter). Rules: the Star is dark until the first big
part, then owns it. The Chorus answers in turn, left to right, one per beat, and turns round every
eight bars. Lines carry the rise, filling toward the Star. The Stage carries the quiet parts. A
door gets light through its crack, a frame a picture, a box its edges. Controllers take the
palette and the hit through their light bars (`/lightbar/*` is already a cue value). The owner
sees the cast as chips on the map, **Star: door**, and changes it with a click.
**Files.** new `autoshow/cast.rs`, `autoshow/mod.rs` (replace `canvases` and the single accent
list), `crates/lumap-session/src/state/music.rs:566` to hand over features as it hands over
`soft`, the surface inspector.
**Needs.** `a-show-with-a-story`. A scan makes it better; without one, shape, name and place are
enough.
**Risk and fallback.** One surface only: use its own edges and thirds as the chorus. Many
surfaces: the chorus chases in groups, none are left out.
**Done when.** With a door, two frames and a box in any order, the door is the Star, the frames
are lit one after the other in order of place, and no two of the chorus start together in a chase.
Visible: light walks across the room. **Size** medium. **Value** 5. **Sure** 4.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.

Added 2026-12-22 (to-do review).

Checked: `canvases` is in `crates/lumap-core/src/autoshow/mod.rs`; `crates/lumap-session/src/state/cast.rs`
exists already and is about casting to a screen, not this: name the new file so the two are
not confused (the task says `autoshow/cast.rs`; `autoshow/parts.rs` would be clearer).
`a-show-with-a-story`, named under Needs, is still open.

UI/UX:
- Where: on the canvas in Design each surface carries a small chip with its part in words,
  "Star: door", shown when the show maker's card is open or on hover, not all the time.
- Words a person understands, with the stage words as they are: Stage "the big wall", Star
  "the one thing everybody looks at", Chorus "things that answer each other", Line "edges
  that light runs along", Spark "small bright accents", Reading "good for words", Keep dark
  "left unlit". The hover line of each chip is that sentence.
- Changing it: click the chip, pick another part from a list (accessible name "Part of
  <surface>", reachable by Tab and the arrow keys). A part chosen by hand is kept when the
  show is made again and is marked "chosen by you"; "Let lumap choose" puts it back. One undo
  step each.
- Mistakes: two Stars is allowed (they take turns) and said so; no Star at all: lumap picks
  one and says which. "Keep dark" on the only surface warns: "Nothing would be lit."
- During a show the chips are not drawn on the projector, ever; changing a part while live
  takes effect at the next cue, not in the middle of one.
- The parts are kept in the show file (an optional field with a default, so no schema bump)
  and have a parameter address only if they are meant to be driven live: probably not.
- Guide: `docs/perform/show-maker.md` ("How the show maker chooses"); `docs/terms.json` for
  the seven words; `CHANGELOG.md` line.

Done looks like, added: a UI test opens the show maker, finds the chip "Star: door" on a
project with a door, two frames and a box, changes it by the list and makes the show again
with the choice kept.

Split when taken:
1. The card for each surface and the one function that casts it (core, no UI), used by
   `autoshow` in place of `canvases`.
2. The chips and the list to change a part.
3. The other callers (the ambient designer, the library's suggestions) use the same card.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
  - `docs/perform/show-maker.md` -- automatic show planning, song structure, and transitions.
  - `docs/perform/music.md` -- soundtrack, tempo/metre strip, markers, and live music edits.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-every-surface-knows-its-part.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3 asked for a-show-with-a-story in depends; not added: a-show-with-a-story already depends on this to-do (through its chain), so it would be a cycle. This one comes first. It owns the seven parts (room-designs-itself now uses them).
