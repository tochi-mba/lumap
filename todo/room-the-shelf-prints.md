---
id: room-the-shelf-prints
title: New room effect: The shelf prints, a paper strip feeds out from under a real shelf
status: open
priority: 3
area: library
files: [crates/lumap-app/src/editor/panels/steps/content_features.rs, crates/lumap-session/src/state/objects.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

(Room features)

Pitch: A strip of paper feeds out from under your real shelf, printing as it comes, hangs there,
is torn off, and flutters down to the next shelf.

The moment: It prints your name. Or the message that just arrived.

How it works: In the Room features list, *Print from here* stands beside *Put light here*. The
strip comes out exactly at the ledge line a row at a time, with a jerk for each row, curls at its
lower end, hangs straight down even when the ledge leans, tears at about ten rows and falls,
landing on a lower ledge if there is one. It prints words you type, notifications, the to-do list
or the song that has just started. It is a flat strip on the wall, right from every seat. The scan
is what gives it a ledge; without one the button is not there.

Settings: What it prints; width (120 to 360 projector px, default 240); how often (when there is
news, or every 1 to 30 min); printer sound (off).

Built from: `crates/lumap-app/src/editor/panels/steps/content_features.rs`, `put_light_on_feature`
in `crates/lumap-session/src/state/objects.rs` (a surface hung below the ledge in place of one on
it), and the words and fonts of the notification banner in `crates/lumap-sources/src/banner`.

Hard part: Words need a sharp place. Check the blur just under the ledge before offering it, and
keep letters at least 40 projector px high, which is about nine letters a row at the default
width.

Done when: Nothing is ever lit above the ledge line, every row can be read in a render, and the
strip hangs upright from a ledge leaning 10 degrees (tests).

Size: small. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-the-shelf-prints.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
