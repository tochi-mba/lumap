---
id: ui-design-system-unify
title: Unify REX theme tokens, status pills, cards, modals, and clean accessible labels
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/theme.rs, crates/lumap-app/src/editor/panels/dialogs.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/steps/rules_ui.rs, crates/lumap-app/src/editor/panels/steps/companion_ui.rs, crates/lumap-app/src/editor/panels/steps/lamp_ui.rs]
depends: []
added: 2026-12-10
---
Add theme::pill_tone(ui, text, PillTone::{Neutral, Signal, Live}), theme::card(), theme::modal_frame(), theme::primary_button_enabled(), theme::WARNING (amber for non-fatal scan warnings), and theme::HOVER. Replace private controllers::status_pill, raw Color32 literals across rules_ui/companion_ui/content_widgets/room/wall, the orange Signal swatch mismatch in lamp_ui.rs, and inverted LIVE vs muted pills in show/gamepad_ui/rules_ui/panels/scan/camera. Replace visible ID-suffixed kittest labels (Name ({id}), Delete rule {id}, Settings {id}, GO {name}, Remove zone {id}) with ui.push_id plus clean labels, standardize copy (Automations, Ambient), and fix the 11 broken multiline tooltip spaces in ambient.rs. Done when all panels use shared REX primitives with zero off-theme raw colors or ID-leaked labels.
