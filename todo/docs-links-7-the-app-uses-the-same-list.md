---
id: docs-links-7-the-app-uses-the-same-list
title: Keyword links 7 of 7: the app explains its own names from the docs term list: a tooltip with the sentence, and the way to the page
status: open
priority: 2
area: app
files: [crates/lumap-app/src/editor/panels/param_menu.rs, crates/lumap-app/src/editor/panels/steps/lamp_ui.rs, crates/lumap-app/src/editor/panels/widgets.rs, crates/lumap-core/src/haptics/choice.rs]
depends: []
added: 2026-12-15
---

The owner's wish (2026-12-15): as on Wikipedia, a reader who does not know a word, for example
"Light Bridge", clicks it and comes to the place that explains it; "literally all keywords; the
docs must be perfect". Found by reading every page of `docs/nav.json`, What's new and the landing
page, and every name on the app's screens.

What is wrong: of 156 terms that stand on the app's own screens, about 68 have no tooltip or note
where they stand (counted by script: no hover text, hint or small note within a few lines of the
label, so check each). Among them: Room Lamp, Hold my shade, Glow through shows, Edge blending,
Gamma, Whole room, Quick Scan, Calibration Studio, Locate controller, Style pack, AI Companion, Wake
word, Camera learn, MIDI learn, Stage Kit, Phone remote. Those that have one say it in other words
than the docs.

What to do:
1. `docs/terms.json` is embedded in the binary (`include_str!`; parse once). A helper in
   `editor/panels/widgets.rs`: `term_label(ui, "Light Bridge")` draws the label with the sentence as its
   hover text and its accessible description. Unknown name: a test fails, the app shows the plain
   label.
2. Use it on section headers and labels of the 68, and where a hand-written tooltip says the same.
   Where the tooltip says more (a range, an OSC address, why it is greyed out), keep it and put the
   sentence first. `LampTile::help()` in `haptics/choice.rs` gives way to the list.
3. The right-click menu's "Help for this" and the small "?" of app-help-opens-docs take their page
   from `goes_to`. Do not make a second table there. The rules of that task hold: never open a
   browser in show mode or while a projector window is open.
4. The phone remote's page shows the same sentence under a "?" for the names guests meet (GO,
   Blackout, Mote, the games).

Edge cases: no more than one "?" to a card. A tooltip never covers the thing it explains. Touch: a
long press shows it (egui does). The words follow one-word-for-one-thing: when a name changes there,
it changes in the list and `also` keeps the old one.

Done when: a test walks the labels of every workspace and finds a description for each N and W term
it meets; a UI test reads the Light Bridge tile's description; the two lists cannot differ, as there
is one.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/controllers.md` -- controller pairing, roles, and room location.
  - `docs/rig/sticks-and-rumble.md` -- stick calibration and haptic feedback.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-docs-links-7-the-app-uses-the-same-list.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
