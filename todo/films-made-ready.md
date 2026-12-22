---
id: films-made-ready
title: lumap makes its own copy of a film: it starts at once, jumps at once and leaves the processor alone
status: open
priority: 3
area: media
files: [crates/lumap-sources/src/video/mod.rs, crates/lumap-sources/src/source_set.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

The plan: Films made ready.

**What.** When a film is added, lumap makes its own copy in the background: upright, even rate,
normal colours, the size the wall needs, every picture stored whole.

**Why the user would notice.** A pill, "Getting ready 60 %". Then a film that starts at once,
jumps at once and leaves the processor alone.

**How.** An ffmpeg job at low priority into a cache folder (key: path, size, date, target size).
Use a format that stores whole pictures and that the bundled LGPL ffmpeg can write. Compare MJPEG,
ProRes and Hap once for decoding time and size, and keep one. `VideoSource` opens the copy when
there is one, the original until then. Keep at most 20 GB, the oldest go first, shown in
**Settings**. Never while live.

**Files.** New `crates/lumap-sources/src/video/ready.rs`, `video/mod.rs`, `source_set.rs`,
`panels/steps/content.rs`, the settings.

**Needs.** `phone-films-just-work`. If NV12 alone meets step `missed-pictures-counted`'s goal,
this can wait.

**Risk and fallback.** Disk space: such copies are many times larger. Films over 20 minutes stay
as they are.

**Done when.** A test film's copy has the right count, rate and shape, and a jump shows its
picture within 100 ms.

**Size:** medium. **Value:** 3. **Sure:** 4.

It replaces the other half of overhaul-p8-gpu-shaders-nv12-video. Measured there: NV12 in place of
RGBA carries 62.5 percent less and gave the first picture in 480 ms instead of 800 ms, so try that
first, and make copies only if films are still late. A folder of pictures is read whole today, up
to 2,000 of them: keep only those near the one on show, 64 MB at most.

Read from the code on 2026-12-15, not run on the rig: line numbers may have moved. 'Tried' means
ffmpeg and ffprobe were run on small made-up films.

Added 2026-12-22 (to-do review).

Checked: `phone-films-just-work` and `missed-pictures-counted`, named under Needs, are not on
the list any more. The text says to try NV12 first and make copies only if films are still
late: so the first step of this task is a measurement, and it may end there.

UI/UX:
- A small pill on the film's tile and card in Design: "Getting ready 60 %". Hover: "lumap
  is making its own copy so this film starts and jumps at once. You can use it meanwhile."
  The film plays from the original until the copy is done; nothing is blocked.
- Failures: not enough disk ("No room to get this film ready. It plays as it is. Free space
  or raise the limit in Settings."); ffmpeg missing or failed ("Could not get this film
  ready. It plays as it is."), with the reason in the log.
- Settings, under Video (`crates/lumap-app/src/editor/panels/settings.rs`, where "ffmpeg found ..." is): "Films made
  ready: 3.2 GB of 20 GB", a field for the limit with an accessible name, and a button "Clear
  them" that asks first ("Films will be made ready again when used") and removes only lumap's
  own cache folder, never a person's film. A reviewer reads that deletion.
- Never while live: in a show no copy is started, and one in progress is paused; the pill
  says "Waits until after the show".
- The pill is words and a percent, not colour alone. Nothing on the phone remote.
- Guide: `docs/design/media.md`; `docs/reference/troubleshooting.md` ("a film is slow to
  start"); `CHANGELOG.md` line.

Done looks like, added: a UI test adds a film with a fake encoder (`FakeEncoders`), sees the
pill reach 100 % and the source open the copy; in show mode no job starts; "Clear them"
empties the cache folder and nothing else.

Split when taken:
1. Measure NV12 against RGBA on the test films; stop here if films start in time.
2. `video/ready.rs`: the job, the cache key, the format chosen by measurement, `VideoSource`
   opening the copy.
3. The pill, Settings and the limit.
4. The folder of pictures kept to those near the one on show (64 MB), which is a different
   fault and could be its own to-do.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-films-made-ready.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
