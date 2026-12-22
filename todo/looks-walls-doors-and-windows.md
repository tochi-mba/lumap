---
id: looks-walls-doors-and-windows
title: Window light 1.8 times larger
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/window.rs, crates/lumap-sources/src/generator/window_tests.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5): the light of *Window light*
(`crates/lumap-sources/src/generator/window.rs`) 1.8 times larger. Split 2026-12-22; the other
looks of this task are now `looks-bricks-laid-to-fit`, `looks-night-windows-lived-in` and
`looks-falling-blocks-real-pieces`, and "Rain on glass" was always `looks-fire-water-and-sky`.

Done looks like: the window is 1.8 times its old size wherever the surface has the room, whole and
unstretched on a door, a square and a wide wall at every hour; no place brightens by a tenth of
full light more than three times in a second at any speed with any music. An hour dragged by hand
is finished in `window-light-hour-eased`.

UI/UX: nothing new is pressed. The name, the settings and the OSC addresses stay, and an old show
opens with the same look, drawn larger: say so in the `CHANGELOG.md` line.

## Docs & ADRs to update

- `docs/design/library.md` (the branches no longer sway with the bass), `CHANGELOG.md`,
  `tryout/window-light-reads-as-real-light.md`; then `cargo xtask docs`.

Note (2026-12-22, worktree-agent-afd79ff85adcf438d): Written 2026-12-22, not built or run: see docs/plans/untested/looks-walls-doors-and-windows.md
