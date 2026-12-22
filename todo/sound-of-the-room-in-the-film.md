---
id: sound-of-the-room-in-the-film
title: Music from another program is in the film too
status: open
priority: 3
area: record
files: [crates/lumap-sources/src/recorder/sound.rs, crates/lumap-app/src/editor/panels/steps/record.rs]
depends: [hear-anything-the-computer-plays]
added: 2026-12-15
---

The plan: The sound of the room.

**What:** music from another program in the film too.
**Why you would notice:** films of evenings with your own playlist are no longer silent.
**How:** a choice on the Recording card: **The show's songs** (as now), **What this computer
plays** (samples from `hear-anything-the-computer-plays`, which brings the `wasapi` crate). It is
written as a second sound track beside the film and mixed when it finishes, with the camera's
delay. Later **A microphone**, for voices.
**Files:** `recorder/sound.rs`, `record.rs`, and the `live_input/system_sound.rs` of that task.
**Needs:** `hear-anything-the-computer-plays`, and `camera-delay-measures-itself` (not on the list: done or renamed). **That task
promises on screen "The sound is never saved or sent".** This would make it untrue, so it needs
its own switch and its own words: "The sound is saved in the film, on this computer only".
**Risk and fallback:** it would also record notification sounds; say so next to the choice. Where
it cannot start, film without it and say so.
**Done when:** a fake sound source ends up in the film at the right second; the choice is off by
default.
**Size:** small once that task is done. **Value** 3. **Sure** 4.

**Order:** 3, 2, then 1 (they share one idea: can this camera be trusted?), 4, 9, 5, 8, 6 (guide),
7, then the rest.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

The Recording card: `crates/lumap-app/src/editor/panels/steps/record.rs` (Perform; there is also a *Recording* section in Settings, `panels/settings.rs`). The film's sound: `crates/lumap-sources/src/recorder/sound.rs` (and `record/sound.rs` for the writer). `live_input/system_sound.rs` comes with hear-anything-the-computer-plays. "camera-delay-measures-itself" is not on the list under that name: find what it became, or say the delay used. The paragraph "Order: 3, 2, then 1..." refers to a numbered list of the audit this came from, not to anything in this file: ignore it.

## UI/UX (beyond what the task already words)

- Where: the Recording card, a choice *Sound in the film*: *The show's songs* (default), *What this computer plays*, later *A microphone*. An accessible name on the choice; each option by keyboard.
- Choosing *What this computer plays* shows two lines before anything is recorded: "The sound is saved in the film, on this computer only." and "Everything the computer plays is recorded, also message sounds and calls." It stays off until chosen, for every show; it is a preference of this computer, not of the show, so a show sent by somebody else cannot turn it on.
- The other task's promise on screen ("The sound is never saved or sent") must change in the same change to stay true: "never sent; saved only if you choose it for a film".
- While recording, the card and the recording mark say what is being recorded: "Recording: picture and this computer's sound."
- Failure: "lumap could not record this computer's sound. The film has no sound." The film is still made.
- A film in progress when the choice is changed keeps the choice it started with.
- Live show: recording runs in shows as today; nothing about it is on the projector.
- Guide: `docs/perform/recording.md`. CHANGELOG under Added. It records what a person may not expect: reviewer who did not write it.

## Test that drives the real way in

A fake sound source and the fake encoder (`FakeEncoders`): a UI test chooses the option on the Recording card, starts and stops a film, and finds the fake source's samples in the film's second track at the right second; a second test finds nothing recorded with the default.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-sound-of-the-room-in-the-film.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
