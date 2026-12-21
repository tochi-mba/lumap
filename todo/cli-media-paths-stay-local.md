---
id: cli-media-paths-stay-local
title: The CLI and the library menu resolve media paths through the local-path rule
status: open
priority: 2
area: app
files: [crates/lumap-app/src/cli.rs]
depends: []
added: 2026-12-21
---
Left from show-file-paths-stay-local (2026-12-21). cli.rs about 364 runs ffmpeg -i without -protocol_whitelist; editor/panels/steps/library_menu.rs about 310 joins base_dir() itself instead of calling resolve; check the CLI's base folder is absolute. Ambient sounds (ambient_sound.rs) are refused only by the backstop and get no sentence of their own. The other PowerShell builders in live_input/os.rs were not reviewed for paths that can become code. A show's failed-to-open line is replaced when opening also has a repair message (state/mod.rs open_with).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
