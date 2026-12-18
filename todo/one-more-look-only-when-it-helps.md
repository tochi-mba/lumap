---
id: one-more-look-only-when-it-helps
title: lumap asks for one more look only when it knows it will help
status: open
priority: 1
area: scan
files: [crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs, crates/lumap-control/src/web/mod.rs]
depends: []
added: 2026-12-15
---

The plan: It asks once, and only when it helps.

**What:** at the end of a scan lumap decides whether one more look is worth it. Usually it says
"One look was enough". Otherwise it asks for **one** photo, says why, and takes no for an answer.
**Why you would notice:** there is no card to understand and no counting to three.
**How:** decide in this order.
1. *Flat:* one flat fit explains 95 % of the readings within their noise, and no shadow or glare
   covers more than 2 % of the picture. Say "One look was enough: this wall is flat."
2. *Known well enough:* from the solver's own doubt, work out how unsure each surface corner is.
   If all are under 1 camera px, say "One look was enough."
3. Otherwise try eight places around the camera: 20 and 35 degrees to each side, and the same a
   head lower or higher. For each, add what a photo there would teach (the sums the solver already
   makes) and the hidden strips it would see past known steps. Offer the best one if it at least
   halves the worst corner's doubt or uncovers 2 % of the picture.
4. The words name the gain: "One photo from the left would show the side of *Box 2* and set its
   size." Buttons: **Take one more look** and **Good enough**. Ignored for 20 seconds, the
   question goes away; the scan was already kept.
5. The wall shows `tags-while-you-carry-the-camera`'s tag picture. Two ways to take the photo:
   hold the scanning camera still somewhere else (lumap takes the picture by itself), or use any
   phone: scan a code, one button opens its own camera, and one photo is sent to lumap over the
   home network.
6. Afterwards: "Better: *Box 2* is now sure to 2 mm", or "That look changed nothing".

**Files:** new `lumap-vision/src/next_look.rs` (replaces `suggest_next_pose`),
`lumap-app/src/editor/panels/scan/{done,walkaround_ui}.rs`; for the phone button
`lumap-control/src/web/` and `lumap-control/assets/`.
**Needs:** `tags-while-you-carry-the-camera` for the picture and the reading. The phone button
needs an upload door of its own: today's page takes 64 KB at most (`web/mod.rs:562`).
`phone-page-is-a-camera` needs the same door, so build it once. A file button should work on the
plain link too, without the certificate. This replaces the full second pass of the full second
look in most rooms; that pass becomes 8.
**Risk and fallback:** the photo comes through another lens than the scan's; the solver treats it
as its own (worked out: still 2 mm). Fewer than 12 tags, or a fit over 2 px: "That photo did not
fit. Nothing was changed."
**Done when:** on synthetic rooms the flat one never asks; a room with a 30 cm deep box asks, and
the offered side uncovers more than the other in 9 rooms of 10; one photo takes the box's depth
error from over 10 mm to under 4 mm. On the wall: one photo, about 15 seconds from asking to done.
**Size:** medium. **Value** 5. **Sure** 4.

The ideal screen.

There is no walkaround card. There is a scan.

```
 On the laptop, while you carry the phone in      On the wall
 +----------------------------------------+       +---------------------------+
 | AIM THE CAMERA                         |       | [tag] [tag] [tag] [tag]   |
 | [ live picture ]                       |       |    Put the camera here,   |
 | It sees the whole projection.          |       |       then let go         |
 | Put it down and the scan starts.       |       | [tag] [tag] [tag] [tag]   |
 +----------------------------------------+       +---------------------------+
```

Most scans end like this, with nothing to decide:

```
 | SCANNED   7 surfaces                              |
 | One look was enough.                              |
 | [ See them in Map ]   Close                       |
```

Some end like this:

```
 | SCANNED   7 surfaces, 1 not sure                  |
 | One photo from the left would show the side of    |
 | Box 2 and set its size.                           |
 | [ Take one more look ]   Good enough              |
 |   With this camera    With another phone          |
```

Signal colour is on one button only. Afterwards a line adds "Box 2 is now sure to 2 mm". The views
sit in the scan's details as small pictures (*This camera*, *On the way in*, *Your photo*), each
with how well it fits and **Remove**. The room map lives in Map as *Room in 3D*, with real camera
places and no invented ones. Seats are added where they are used, on the illusion's card: **Hold
up the phone where you sit**. Every button has a spoken name, and the wall's words also appear as
a status line for screen readers.

Paths are under crates/ unless they start with docs/ or todo/. Read from the code of 0.14.0 and 11
saved scans of one room on 2026-12-15. Proved: the code can only do that. Measured: a script over
saved scans. Worked out: a made-up room, best case. Stages 1 to 8, their order and who owns what
are in docs/plans/one-scan.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-one-more-look-only-when-it-helps.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
