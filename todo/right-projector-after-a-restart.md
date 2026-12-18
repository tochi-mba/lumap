---
id: right-projector-after-a-restart
title: The show opens on its own projector after a restart or on another socket, and fits a new size
status: open
priority: 2
area: app
files: [crates/lumap-session/src/displays.rs, crates/lumap-app/src/editor/frame.rs, crates/lumap-sources/src/source_set.rs, crates/lumap-sources/src/live_input/awake.rs, crates/lumap-core/src/project/output.rs, crates/lumap-app/src/editor/displays.rs, crates/lumap-app/src/editor/outputs.rs]
depends: []
added: 2026-12-15
---

The list of smaller faults below is kept whole: each line that this task does not mend belongs in
the change that touches its file.

What is wrong: smaller things.

- **Wrong screen after Windows renumbers (suspected).** `lumap-session/src/displays.rs`
  `placed_on_index` trusts the name `\\.\DISPLAY2` before position
  and size. If the numbers move, an always-on-top window can cover the laptop.
- **Another size half way (seen in code).** The picture is stretched to the new size in silence.
  Nothing compares the display with the projector's saved size or the scan's.
- **A sleeping laptop (suspected).** The show's clock is the time since the start
  (`frame.rs:13-15`). After an hour's sleep, a cue list that runs by itself has run out.
- **Content is drawn for nobody (seen in code).** `poll_sources` draws for surfaces whose
  projector is off, and under blackout or a master of 0.
- **One change of room light redraws everything (seen in code).** `source_set.rs:567` throws away
  every kept picture, also photos.
- **The blame is incomplete (seen in code).** `source_set.rs:323-336` stops its clock before the
  style pass, so "heaviest" leaves that out.
- **Old help.** `docs/images/steps/golive.png` shows the old four steps and "F10: Go live without
  the check", which is no longer true.

The plan: The right projector, whatever Windows calls it.

**What.** Remember the projector itself, not its number, and handle a new size well.

**Why the user would notice.** After a restart or on another socket the show opens on the
projector, never on top of the laptop. A projector that comes back at 1280 x 720 still fits its
surfaces.

**How.** Add `identity` to `Placement`: a hash of the monitor's interface name, so the show file
holds no serial number. Read it in a helper beside `awake.rs`, the same way: a hidden PowerShell
with `EnumDisplayDevices`, on a thread, only when the list of displays changes. Match order:
identity, position and size, number. Never choose the editor's display while another is free. On a
new size of the same shape, say "Now 1280 x 720. Everything still fits." On another shape, keep
the old shape inside black bars and offer **Scan again**. And when the clock jumps by more than 5
s while live, move the start, so the show goes on where it was.

**Files.** `crates/lumap-session/src/displays.rs`, `crates/lumap-core/src/project/output.rs`, a
new thin module in `crates/lumap-sources/src/live_input/`,
`crates/lumap-app/src/editor/{displays,outputs,frame}.rs`.

**Needs.** An optional field, so no schema step. Check on the rig that the name stays the same
over a restart and on another socket; I found nothing that promises it.

**Risk and fallback.** Two equal projectors may look alike: use position then. No helper: today's
rule.

**Done when.** Tests: numbers swapped, same identity, right display; another shape gives bars; a
clock jump of an hour leaves the cue where it was.

**Size:** medium. **Value:** 4. **Sure:** 3.

Read from the code on 2026-12-15, not run on the rig: line numbers may have moved. 'Tried' means
ffmpeg and ffprobe were run on small made-up films.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-right-projector-after-a-restart.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
