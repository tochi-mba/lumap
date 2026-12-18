---
id: phone-wall-inventory-and-item-menu
title: Phone Remote "On the Wall" spatial map and contextual item menu
status: open
priority: 1
area: control
files: [crates/lumap-control/src/web/types.rs, crates/lumap-control/src/web/wire.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-control/src/web/roles.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets/remote.css, crates/lumap-control/assets/remote-companion.js, crates/lumap-control/assets, crates/lumap-session/src/state/control.rs, crates/lumap-session/src/state/ambient.rs, tests/remote]
depends: []
added: 2026-12-18
---
Once a room has several ambient pieces, follower screens, memory pins, wall action buttons, and the Companion spread across walls, reaching for a controller or typing text to tweak one clock chime or move a single widget to another wall feels heavy. The Phone Remote's Room tab should give users an immediate, visual **"On the Wall"** map and contextual bottom sheet menu -- mirroring desktop Spatial Item Menu capabilities with touch-first ergonomics and full surface-anchored spatial audio.

**What to build & every edge case to handle:**

1. **"On the Wall" visual overview in the Room tab:**
   - **Proportional Mini Interactive Room Map:** A compact, dark-room SVG/HTML layout showing every mapped surface (`name` + proportional box) with tiny color-coded item badges (Clock/Pieces, Followers, Notes, Wall Buttons, Companion). Tapping any wall tile filters the list below to that wall; tapping `"All walls"` shows everything grouped cleanly by surface.
   - **Grouped Item Rows (`>= 44x44` px tap targets):** Clear label, item kind icon, compact status pills (`Pinned`, `Hidden`, `Follower`, `Chime: Hourly`, `12m left`), and chevron. Show an inline search/filter box automatically once a room has more than 8 items; keep simple rooms clutter-free.
   - **Empty states:** Each empty wall group offers immediate 1-tap `+ Quick Pin` or `+ Move something here` actions instead of a dead label.

2. **Thumb-reachable Contextual Bottom Sheet (with `prefers-reduced-motion` support):**
   - Tapping any item opens an accessible modal bottom sheet (`role="dialog"`, `aria-modal="true"`, backdrop tap or `Escape`/Close button dismisses) tailored to the selected target:
     - **Move to Wall:** Horizontal row of one-tap destination surface chips. Uses `SafeMap` auto-placement on the destination surface, triggers lumap's smooth 400 ms transition, and plays the spatial snap sound from the destination wall's physical audio position.
     - **Pin / Unpin & Visibility:** Lock/unlock Follower screens (`Pinned here` vs `Auto-follow`), Lock position on ambient pieces, and `Show / Hide` visibility toggle (`aria-pressed`).
     - **Position & Size disclosure:** Expandable `Adjust position & size` drawer containing a miniature 2D surface nudge pad (`(x, y)`), size chips (`Small`, `Medium`, `Large`), and `Bring forward` / `Send back` stacking buttons.
     - **Piece Audio & Chimes quick controls (for Clocks & Pieces):** Per-piece mute chip, quick preset chips (`Silent`, `Soft`, `Classic`, `Bell`), chime interval pill, and `"Test chime on wall"` that rings the sound directly from that item's wall coordinates via `lumap_core::room_sound`.
     - **Memory Pin actions:** `Snooze 15m`, inline note text edit, wake-zone assignment selector, and `Done / Dismiss` with 5-second **Undo toast**.
     - **Wall Button & Companion actions:** `Press button` / `Enable-Disable` for Wall Buttons; `Move beside me`, `Look at me`, `Quiet 1h`, and `Open One-Box` for the Companion.

3. **Save current layout as Atmosphere right from the phone:**
   - Add `+ Save room atmosphere` button next to the Atmosphere chips with a clean inline name input + Save (`POST /api/ambient/atmospheres/save`), persisting directly into `ambient-room.toml` and updating all connected phones via SSE.

4. **Reconciliation, Roles, Safety & Verification:**
   - **SSE live reconciliation:** If the desktop editor, controller, or Companion moves or deletes the item currently open in the phone's bottom sheet, update its wall chip live or close the sheet smoothly with a brief calm toast (`"Clock was removed"`).
   - **Destructive action Undo:** Dismissing a Memory Pin or hiding the last visible Follower shows a bottom 5-second **Undo** toast instead of modal "Are you sure?" popup fatigue (reusing companion/session undo commands cleanly).
   - **Role & Connection guards:** Read-only/muted for `Guest` role (shows `"Room control is restricted on guest links"`); dims controls cleanly when SSE drops.
   - **Strict web hygiene:** Zero inline `<script>` or `<style>`, complete ARIA labels/`aria-pressed`/`aria-expanded`, and comprehensive tests in `tests/remote/wall-menu.test.mjs` plus Rust wire/route tests in `lumap-control` and `lumap-session`.
