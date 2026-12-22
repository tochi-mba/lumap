---
id: menu-the-hidden-widget-buttons-setting-goes
title: The setting for a widget's menu buttons that nobody can reach is gone
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/ambient_room.rs, crates/lumap-session/src/state/spatial_menu.rs, crates/lumap-core/src/widget_controls.rs, crates/lumap-core/src/widget_controls_deck.rs, crates/lumap-control/src/web/second_screen.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22.

**Written on 2026-12-22, not proved.** `edit_widget_control_prefs`, which had no caller, is gone, and so are the reads of
the stored value: the menu on the wall and the phone's list always show a kind's own buttons.
A file that still holds the value opens as before, and the value is ignored. See
`docs/plans/untested/menu-the-hidden-widget-buttons-setting-goes.md`.

**What is left.** The stored value itself. It changes what is written to a file, so it is built, tested and
reviewed before it lands, never written first.

- `RoomAmbient::widget_control_prefs` in `state/ambient_room.rs` (the room file, `ambient-room.toml`): the
  field, `capture`, `apply_to`, and the argument it hands to `set_persisted_configs` in `state/spatial_menu.rs`,
  which ignores it.
- `read_widget_control_prefs`, `write_widget_control_prefs`, `WidgetControlPrefs` and
  `WIDGET_CONTROL_PREFS_EXTRA_KEY` in `lumap-core/src/widget_controls.rs`.
- The `prefs` argument of `deck_for_kind`, `deck_for_item`, `WidgetControlDeck::for_kind` and
  `from_source_kind`, and `apply_prefs_order`. A test in `lumap-control/src/web/second_screen.rs` passes it.

**Done looks like.** None of those names is left. A room file and a show that hold the value open with no error
and no warning. A show keeps the unknown value when it is saved (`Project::extra` does that); the room file
loses it at its next save, which is fine.

**UI/UX.** Nothing a person sees changes: there never was a control for it. No guide page names it.

**Owner decision.** none of D1 to D14 binds it. The lead decided on 2026-12-22 that the setting goes.

## Docs & ADRs to update

- `CHANGELOG.md`: only if a person would notice.
- ADR: none expected; the room file only loses a field nobody could set.

Note (2026-12-22, worktree-agent-ac05c8ba3624669ed): Written 2026-12-22, not built or run: see docs/plans/untested/menu-the-hidden-widget-buttons-setting-goes.md
