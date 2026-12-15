---
id: between-shows-is-black
title: Between shows is black: an ambient scene with nothing to draw never brings the old show back
status: open
priority: 1
area: ambient
files: [crates/lumap-core/src/project/ambient_ops.rs, crates/lumap-core/src/ambient.rs, crates/lumap-session/src/helpers.rs, crates/lumap-session/src/state/ambient.rs]
depends: []
added: 2026-12-15
---
Checked a second time in the code by the session that keeps this list.

What is wrong: **When the ambient scene has nothing to draw, the show lights up instead of black.
Seen in code.**
- What the user meets: a scene made for Evening only. At 23:00 it ends and the show's last picture
  comes on at full brightness and stays until morning. The same if *Ambient brightness* is pulled
  to 0 (slider, phone, MIDI, a rule) or a rule hides the last piece.
- Evidence: "can draw" means level above 0 and a piece at this hour (`ambient_ops.rs:55-61`). If
  not, the mix is 0 at once (`core/ambient.rs:240`) and `helpers.rs:76-81` draws the project as it
  is.
- Fix: this task.

What is wrong: **Energy saver mixes the old show in instead of dimming. Seen in code; the option
is off at first.**
- The saving is multiplied into the mix (`ambient.rs:122-124`), and the show fades in as the mix
  falls. At the default 60 % the wall shows 60 % scene and 40 % show.

The plan: Between shows is black, never the old show.

**What:** When the scene has nothing to show, or is dimmed to nothing, the wall goes dark.
**Why the user would notice:** No leftover picture blazing at 23:00, and no flash of it after a
check.
**How:** `with_ambient_present` takes what is behind the scene: the show, only while handing over
from or to one, else black. The room is the scene's when it is on Auto or asked for, has pieces,
and no show has the room. "Can draw" and "level above 0" stop deciding who owns the wall; they
decide only how much light. The energy saving multiplies brightness, not the mix. The mix falls
over the fade instead of at once when pieces run out. *Off* still gives the show's picture back,
and the button says so. A show with no ambient pieces behaves exactly as now.
**Files:** `core/ambient.rs`; `core/project/ambient_ops.rs`; `session/helpers.rs`;
`session/state/ambient.rs`.
**Needs:** Nothing.
**Risk and fallback:** Somebody may like the show's last picture as a background: they can add it
with *Use what is on the wall*.
**Done when:** Tests: an Evening only scene at 23:30 draws black; level 0 draws black; energy
saver at 60 % draws no show. Visible: the wall fades to dark.
**Size:** small. **Value:** 5. **Sure:** 5.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.
