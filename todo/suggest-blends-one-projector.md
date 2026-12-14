---
id: suggest-blends-one-projector
title: Suggest blends is offered with one projector, where it can do nothing
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/inspectors.rs]
depends: []
added: 2026-12-14
---
Rig's right panel (inspectors.rs, the no-projector-selected branch) draws 'Suggest blends' unconditionally; with a single projector there is no overlap and the press changes nothing, with no word why. Do: add_enabled on two or more placed projectors with on_disabled_hover_text('Blends need two projectors that overlap'). Done: a UI test with the one-projector demo finds the button greyed out with that reason; docs/manual.md section 4 step 2 then says so.

Note (2026-12-14, todos-batch-10): The button is greyed with its reason and tested (batch 10). Left: the docs/manual.md line in section 4, step 2.
