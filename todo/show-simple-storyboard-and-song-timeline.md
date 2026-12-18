---
id: show-simple-storyboard-and-song-timeline
title: Make building and playing shows simple with a visual Storyboard, plain-English timing, and 1-click Remix
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/steps/show.rs, crates/lumap-app/src/editor/panels/steps/cue_menu.rs, crates/lumap-app/src/editor/panels/steps/beat_strip.rs, crates/lumap-session/src/state/cue_edits.rs]
depends: []
added: 2026-12-18
---

Most people opening Perform (`crates/lumap-app/src/editor/panels/steps/show.rs`) do not think in theater DMX cue tables (`cue_1`, hold seconds, manual GO waits, auto-generated beat hits). Someone with ADHD or anyone making their first room show wants an immediately intuitive visual storyboard (like CapCut / iMovie / Slide Deck) where they can see what the room looks like, press play, tap to tweak, and never get lost.

Make Perform effortless by default while keeping full cue power one toggle away:

1. Two-mode view switcher at the top of Perform: **Storyboard** (default for new/casual shows) and **Cue list** (for stage operators wanting every row, time, and hit toggle):
   - Auto-switch safely when opening older shows or preserve view preference in panel UI state without changing `.lumap.toml` `SCHEMA_VERSION`.

2. Visual Storyboard cards (replaces raw technical cue cards in Storyboard mode):
   - Render each scene / moment as a compact, scannable visual card with:
     * A miniature **room thumbnail** (rendered/approximated from the cue's lit surfaces and colors against dark `#0d0e11` background so you literally see *which* walls/doors light up in this moment!).
     * Editable plain-English name (e.g. `Verse - Calm blue wall`, `Chorus - Gold burst`, not raw `cue_04`).
     * One short plain-English timing pill with 1-click popover presets instead of cryptic numbers:
       - `Until next song part` (or `At 0:42 - Chorus drop` when synced to a soundtrack)
       - `Stay for 10 s` / `Stay for 20 s` / `Custom seconds...`
       - `Wait for my click (Next)`
     * One short transition pill: `Snap on the beat`, `Smooth fade (1 s)`, `Slow melt (3 s)`, or `Flash blackout`.
     * Direct hover/inline icon actions (>= 24 pt targets): **Play from here**, **Remix look** (1-click *"Try another look"* cycling colors/patterns on just this moment without rebuilding the whole show!), **Duplicate**, and **Delete** (single undo step).
   - Auto-generated hit cues (`cue.is_hit()`) remain tucked quietly behind a simple `"Beat flashes: On/Off"` badge on the parent moment card in Storyboard mode instead of cluttering the list.

3. 1-click **"Save room as next moment"** & interactive timeline scrubbing:
   - Big calm primary action right above/below the Storyboard: **"+ Save current room as moment"** -- whatever is currently playing/glowing on the Canvas is captured cleanly as the next scene with a smart default fade and auto-named (`Moment 3`).
   - Clicking or dragging along the song strip (`beat_strip.rs`) in Storyboard mode scrolls cleanly to the active moment and updates the Practice Wall preview live as you scrub!

4. Calm empty-state starter (never a blank intimidating table):
   - When a show has `<= 1` moment, render a 3-step visual starter card:
     1) **Add a song** (or click **Quick-make from song**), OR
     2) **Paint a look on your walls**, then click **+ Save current room as moment**, then
     3) Press **Preview in Practice Wall** or **Go live**.

5. Accessibility & invariants:
   - Every card action has clear `WidgetInfo` accessible labels, keyboard navigation (`Up`/`Down`/`Enter`/`Space`), ASCII-only punctuation (`-`/`--`), zero new inline clutter, and keeps every edited file <= 1000 lines and functions < 100 lines.

Done: Perform defaults to a clear visual **Storyboard** mode with room thumbnails, plain-English timing/transition presets, 1-click **Remix look**, **+ Save current room as moment**, calm 3-step starter, and 1-click toggle to **Cue list**, with UI tests in `lumap-app` and updated screenshots in `lumap visuals`.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/music.md` -- soundtrack, tempo/metre strip, markers, and live music edits.
  - `docs/perform/cues.md` -- Perform Storyboard / Cue list workflow and transitions.
  - Expand `docs/perform/cues.md` & `docs/perform/music.md` with Storyboard & Marker sections + add dark-room screenshots under `docs/images/`.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-show-simple-storyboard-and-song-timeline.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
