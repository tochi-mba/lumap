---
id: after-first-light-tomorrow
title: After first light: Play it on the wall now, a reopened show asks to light the wall, and Save offers a name
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/first_light/words.rs, crates/lumap-app/src/editor/panels/dialogs_io.rs, crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/mod.rs]
depends: []
added: 2026-12-22
---
Written 2026-12-22 and not built or run (`docs/plans/untested/after-first-light-tomorrow.md`): the
last page's line about tomorrow, the pill's *Wall: on* / *Wall: off*, *Go to Rig* on a camera
error, *Scan my room* on an empty show, and *Start fresh instead* kept over a restart. Do not
start those again.

What is left lights a projector or writes a show file, so it is built, tested and reviewed by a
second agent before it lands (`docs/plans/untested/README.md`):

1. **Play it on the wall now** as the last page's bright button. With a projector the wall is lit
   already on that page, so settle first what it does: say so and stay, light a projector that was
   closed, or, on the practice wall, ask for a projector. *Open my show* then becomes *Change
   things*. `ui_tests/first_light_tests.rs` presses *Open my show* and Enter on the bright button,
   so those tests change with it.
2. **Put it on the wall?** when a show opened from Recent shows has its projector plugged in: a
   small card, *Yes, light the wall* and *Not now*, not asked again for that show in this sitting,
   and in the command palette ("Put it on the wall"). With no projector it says "No projector is
   plugged in" and offers *Look again*. It never lights the laptop's own screen, never opens a
   window by itself in a live show, and Blackout works while it is up. By reading, `Pending::Open`
   opens no window; only *Put last night's show back on the wall* does. Confirm by running. The
   opening is in `editor/mod.rs`.
3. **Save on an untitled show** offers the show's name in Documents/lumap (`panels/dialogs_io.rs`,
   `save_project`, today `show.lumap.toml` with no folder). First light's own rule is
   `lumap_session::first_light::name` (`free` never gives a name that is taken).
4. **Scan my room over the untouched demo** still scans into the demo. Decide whether it makes a
   show for the plugged-in displays first, as *Create 1 projector* does.
5. In `docs/ordinary-names.txt`, delete the line `Output: Off`: no screen says it now, and
   `cargo xtask check-site-docs` fails on it. Then `cargo xtask docs`.
6. In `docs/get-started/first-light.md`, "Doing it again": say that the show plays while lumap is
   open, and that *Put last night's show back on the wall* lights it tomorrow.

Every new button is reached by Tab and has a name. Each part has a UI test that presses the
buttons by name.

## Docs & ADRs to update

- User documentation pages: `docs/get-started/files.md`, `docs/get-started/first-light.md`; CHANGELOG.
- UI copy, glossary & validation: `docs/terms.json`, `docs/ordinary-names.txt`, and `cargo xtask docs`.
- ADR: none expected.

Note (2026-12-22, worktree-agent-a037e56f7946b3844): Written 2026-12-22, not built or run: see docs/plans/untested/after-first-light-tomorrow.md
