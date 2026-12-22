---
id: camera-put-down-anywhere
title: Put the camera down anywhere and it knows where it is
status: open
priority: 3
area: scan
files: [crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/scan/store.rs, crates/lumap-app/src/editor/moved.rs]
depends: [tags-while-you-carry-the-camera]
added: 2026-12-15
---

The plan: Put the camera down anywhere.

**What:** after the first scan, a moved camera needs no new scan: a second of the tag picture
tells lumap where it stands now.
**Why you would notice:** you can pick up your phone during the evening and put it back roughly.
**How:** the room's points and the lenses are known, so the new place is six numbers from the
tags. Make the new camera map by sending each known point through the new place, nearest first, so
that hidden ones drop out. Points never seen before stay unknown. Follow, shadows, presence, paint
and the wall check then read a map that is right again. It widens `ScanData::shifted`, which only
slides.
**Files:** `lumap-session/src/scan/{data,store}.rs`, `lumap-app/src/editor/moved.rs`.
**Needs:** `tags-while-you-carry-the-camera` and `lenses-remembered`, and a room with depth; on a
flat wall one flat fit is enough.
**Risk and fallback:** over 2 px of error: ask for a scan as today. During a show do it only on
request, because the tag picture is bright.
**Done when:** on the synthetic room, after moving the camera 1 m, 95 % of the new map is within
1.5 camera px of a fresh scan; a moved *projector* is recognised and refused. On the wall: move
the phone, wait a second, and shadows still fall in the right place.
**Size:** medium. **Value** 4. **Sure** 4.

Paths are under crates/ unless they start with docs/ or todo/. Read from the code of 0.14.0 and 11
saved scans of one room on 2026-12-15. Proved: the code can only do that. Measured: a script over
saved scans. Worked out: a made-up room, best case. Stages 1 to 8, their order and who owns what
are in docs/plans/one-scan.md.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-session/src/scan/data.rs` and `store.rs`;
the "has it moved" flow a person sees today is `crates/lumap-app/src/editor/moved.rs` with
`put_back.rs`. `shifted` was found by grep only in `crates/lumap-app/src/editor/handles/
sides.rs`, not on `ScanData`: find the slide the plan means before starting.
`tags-while-you-carry-the-camera` is in `depends`; `lenses-remembered` is named, is on the list and is
not in `depends`.

Done looks like, added: the synthetic-room numbers are a test anybody can run. A test moves
the fake camera, feeds one second of the tag picture through the session, and then reads a
shadow effect's input: it lands where a fresh scan would put it. A moved projector is told
apart and gets today's "the projector moved" flow. A UI test in `ui_tests/` sees the words
for each outcome.

UI/UX:
- Where: it happens by itself when the camera is found to have moved and no show is
  running. The wall shows the tag picture for about a second; the camera pill says
  "Finding the camera's new place..." and then "The camera moved. lumap knows where it is
  now."
- The tag picture is bright: in a dark bedroom at night it starts at a gentle level, and
  never while somebody is asleep in night mode: then the pill offers *Find the camera
  again* and waits for a press.
- In a show: only on request, from the pill, as the plan says. Never by itself. Blackout
  wins over it.
- Failure, with a next step: "lumap could not tell where the camera is now (2.4 px off).
  *Scan again*" and, for a projector that moved, the words `moved.rs` uses today.
- Undo: the old map is kept until the next scan, with *Use the old place again*.
- An expert sees the error in camera pixels in the hover.
- Docs: `docs/rig/scan.md`, `docs/rig/phone-camera.md`; CHANGELOG.

Size: medium, one change once its two needs are in.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-camera-put-down-anywhere.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
