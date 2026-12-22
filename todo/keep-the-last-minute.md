---
id: keep-the-last-minute
title: Press one button after something good happened and keep the last minute
status: open
priority: 3
area: record
files: [crates/lumap-app/src/editor/record/app.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-sources/src/recorder/takes.rs]
depends: [takes-shelf]
added: 2026-12-15
---
The plan: Keep the last minute.

**What:** press one button *after* something good happened.
**Why you would notice:** the moment everybody laughed is saved, without hours of film.
**How:** when a camera is already on and the owner ticked **Keep the last minute**, write parts of
10 s to the temp folder and delete those older than 60 s. `Shift+R`, a controller button, the
phone or OSC `/record/keep` joins them into a take. Later, mark good places by themselves: music
drops, a controller shake, many people moving, a cue that starts. The shelf shows them as dots on
a film.
**Files:** `recorder/`, `record/app.rs`, `shortcuts.rs`, `midimap`, `takes.rs`.
**Needs:** `takes-shelf` and `recording-tells-the-truth` (not on the list: done or renamed).
**Risk and fallback:** it films people, so it is off until ticked, shows in the REC pill while on,
and wipes its parts when lumap closes.
**Done when:** a test keeps exactly the last 60 s; nothing is left in temp after closing.
**Size:** medium. **Value** 4. **Sure** 4.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** crates/lumap-app/src/editor/record/app.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-sources/src/recorder/ (takes.rs, files.rs, writer.rs), the Recording part of the Show step (crates/lumap-app/src/editor/panels/steps/record.rs: `Record now`, `Stop recording`, `Record every show by itself`). `Shift+R` and `/record/keep` were not found by grep: both are new. `recording-tells-the-truth` is no longer on the list (finished 2026-12-22); `takes-shelf` is still open.

**UI/UX:**
- Where: Perform workspace, the Recording card: a tick box "Keep the last minute ready", off in a new show and off after every install. Hint: "While a camera is on, lumap holds the last minute in a temporary place. Press Keep to save it. Nothing is saved until you do, and it is wiped when lumap closes."
- When ticked and a camera is on, the recording pill shows it in words ("Last minute ready") with a shape of its own, so the room can see that a camera is holding pictures. Not a colour alone.
- Keeping: a button **Keep the last minute** on the card, `Shift+R`, a controller button that can be bound, the phone remote's show tab (the owner's link only, not a Room or Guest phone) and OSC `/record/keep` from this computer only, refused from the network (decided, D2: film is kept only by a person at this computer or on the owner's phone link; never a hand sign, a guest link, network OSC or an AI). After it: "Saved the last 60 s" with **Show it** (opens the takes). Pressed within the first seconds: "Saved the last 12 s".
- Mistakes: no camera on: the box says "Needs a camera that is on". Disk nearly full: the box unticks itself and says "Not enough room on the disk to hold the last minute", in the words the card already uses for a filling disk.
- Unticking wipes the held parts at once and says "Wiped".
- Live show: works live; R's rule is decided in todo/keys-that-act-in-a-live-show.md, and Shift+R follows what is decided there. Nothing is drawn on the wall.
- The later part (marking good places by themselves, dots on the film) is its own task.

**Privacy:** it films people. Off until ticked, visible while on, parts wiped on untick and when lumap closes (also after a crash: wipe leftovers at the next start), never sent anywhere. A reviewer who did not write it reads it.

**Done looks like, besides the test above:** a test through the recorder with a fake camera and a fake encoder keeps exactly the last 60 s at 75 s and 12 s at 12 s; closing leaves no file in temp; a start after a kill wipes leftovers; a UI test ticks the box by its label and presses **Keep the last minute**; an OSC test sends `/record/keep`; docs (the recording page under docs/, docs/reference/osc.md, docs/reference/shortcuts.md); CHANGELOG.md.

**Split when taken:** 1. The rolling parts and the wipe. 2. The box, the button, the key, OSC and the phone. 3. Later: marking good places.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-keep-the-last-minute.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D2 decided: keeping the last minute is a recording act, so it is the card's button, Shift+R, a bound controller button, or the owner's phone link; Room phones and network OSC are out. Its Needs line names takes-shelf and recording-tells-the-truth, which are not on the list: done or renamed.
