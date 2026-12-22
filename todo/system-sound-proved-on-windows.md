---
id: system-sound-proved-on-windows
title: The helper that hears the computer's sound is compiled and run on Windows by a test, and its cost is measured
status: open
priority: 2
area: sources
files: [crates/lumap-sources/src/live_input/system_sound.rs, crates/lumap-sources/src/audio/live_ear.rs]
depends: []
added: 2026-12-22
---
Left over from `hear-anything-the-computer-plays` (audited 2026-12-22). Everything after the samples is tested with a fake; the Windows half is only text in a string: no test compiles the C# in `WINDOWS_WASAPI_SCRIPT` (live_input/system_sound.rs), and nothing in the tree says it was ever heard on a real computer.

1. **A test on Windows CI** that the script's C# compiles (Add-Type alone, no Run). A runner may have no sound device: then `NoDevice` within a few seconds is the right answer, and a helper that says nothing is a failure.
2. **Suspected, read and not run:** `TryProcessLoopback` makes its audio client on an MTA thread, and `Run` uses it on PowerShell's own thread, which is STA. WASAPI clients usually cannot be passed between the two (the cast fails with E_NOINTERFACE). The catch around it writes no packet, sleeps and tries the same again, so the default output is never tried: lumap would hear silence for ever and blame the app. Likely cure: start PowerShell with `-Mta`; in any case, when the process capture fails after it was opened, use the default output from then on.
3. A device whose mix is 24 bits a sample is read as silence (only 32-bit float, 16 and 32-bit whole numbers are handled).
4. **Cost, not measured:** processor time of `lumap-outside-ear` and of the PowerShell helper over five minutes in a release build on the laptop. `update_plp` in audio/live_ear.rs scans 121 tempos twenty times a second.

The restarts without a pause are helpers-back-off-and-hide. The check by ear is the try-out card `music-from-other-apps-moves-the-wall`.

UI/UX: none. Done: the Windows job runs the test, and the measured cost is written in the pull request.

## Docs & ADRs to update

- CHANGELOG.md and `docs/perform/music.md` if a person would notice; no ADR expected.
- Implementer note: add any page, screenshot or try-out card you discover while building.
