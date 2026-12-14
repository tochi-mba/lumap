---
id: cli-render-waits-for-widget-files
title: lumap render waits for the widget files before it draws
status: open
priority: 2
area: render
files: [crates/lumap-sources/src/widget/files.rs, crates/lumap-sources/src/widget/mod.rs, crates/lumap-app/src/cli.rs]
depends: []
added: 2026-12-14
---
Widgets now read their files (a Photo frame's folder, a To-do or Day agenda file, .lrc lyrics) on a loader thread in crates/lumap-sources/src/widget/files.rs, so the frame thread never waits on a slow disk; the first call answers with nothing and the picture arrives within a second. The editor redraws, but the headless 'lumap render' in crates/lumap-app/src/cli.rs polls the SourceSet once (sources.poll()) and draws, so a render of a show with a Photo frame or a file-fed widget shows the widget's placeholder text instead of the photo or the file. What to do: add a public 'lumap_sources::widget::wait_for_files(limit: Duration) -> bool' in widget/mod.rs that calls a new 'files::settle' (today a #[cfg(test)] Files::settle on the global loader: make it non-test), and in cli.rs call it for up to a few seconds after the first poll, then poll again before drawing. Done looks like: a CLI test (crates/lumap-app tests beside cli.rs) rendering a project whose Photo frame points at a temp folder with one solid-colour PNG finds that colour in the widget's area of the output.
