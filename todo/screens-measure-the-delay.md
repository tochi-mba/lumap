---
id: screens-measure-the-delay
title: Measure on the quiet laptop what showing a window on the wall costs
status: open
priority: 2
area: perf
files: [docs/plans/screens-on-surfaces.md, crates/lumap-sources/src/live_input/mod.rs]
depends: []
added: 2026-12-15
---

Why: every delay and load figure in docs/plans/screens-on-surfaces.md is a guess or a sum. On
2026-12-15 lumap was open and the processor stood at 100 % all afternoon, so nothing could be
measured.

First: no scan (lab-runs/SCANNING), no show, no lumap, no build, processor under 20 %. Never save or
look at a picture: every command ends in `-f null -`. Change no display setting.

Do, with the ffmpeg that lumap installed (ffmpeg/ffmpeg.exe beside lumap.exe), 5 seconds each:
1. `ffmpeg -hide_banner -benchmark -t 5 -filter_complex
   "gfxcapture=monitor_idx=0:max_framerate=60,hwdownload,format=bgra" -f null -`
2. The same with `max_framerate=30:width=1280:height=720:resize_mode=scale_aspect`.
3. The same as 1 ending in `format=bgra,format=rgba`: what the change of colour order costs.
4. `ddagrab=output_idx=0:framerate=60,hwdownload,format=bgra`, to compare.
5. Delay: a page that counts milliseconds on the laptop, its captured copy beside it (ffplay with
   `-fflags nobuffer -flags low_delay`), one phone photo of both: the difference. Ten photos.
6. By hand, with the owner's yes: does a yellow frame show; what arrives from a display turned by 90
   degrees; what happens on lock (Win+L), on sleep, and when a display is unplugged.

A still desktop sends almost nothing through gfxcapture, so play a film made by lumap itself (a
generator rendered to a file), never something private. Note pictures a second, processor time, and
the graphics load of the ffmpeg process from Get-Counter `\GPU Engine(pid_<id>*)\Utilization
Percentage`.

Done when: the plan's guesses are replaced by figures marked measured, with the date and the
machine, and the plan says whether the ffmpeg way stays or the crate windows-capture (MIT) is
needed. The line (a proposal): over 60 ms of added delay, or over 15 % of the processor for one 1280
x 720 screen at 30 a second, means look again.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/screens-on-surfaces.md` -- already named in task; update behavior and examples to match final code.
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
