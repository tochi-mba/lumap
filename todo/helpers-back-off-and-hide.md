---
id: helpers-back-off-and-hide
title: Helper programs back off, stay hidden and keep passwords out of sight
status: open
priority: 3
area: sources
files: [crates/lumap-sources/src/live_input/system_sound.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (updater, installer, subprocesses). Screen lister and system-sound helper respawn for ever with no backoff or log (screens/win.rs 313-328, system_sound.rs 672-730). The weather curl lacks the no-window flag (widget/weather.rs 39). A Wi-Fi password stays in a temp file for the whole join (actioncam_wifi.rs 836-863) and a network camera's password is in ffmpeg's argv (netcam_ffmpeg.rs 54). Orphans after an abort: ffplay without -autoexit, helpers that track the parent by id.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**What is wanted, in full:** lumap starts small helper programs (PowerShell, curl, ffmpeg, ffplay). Five faults from the review:
1. The screen lister and the system-sound helper are started again for ever when they die, at once and with no line in the log. A helper that cannot run then eats a processor core and tells nobody.
2. The weather's curl is started without the flag that hides its window, so a black window can flash up on Windows, also during a show.
3. A Wi-Fi password is kept in a temporary file for as long as joining takes.
4. A network camera's password is on ffmpeg's command line, where any program on the computer can read it. This one is camera-password-off-the-command-line (security): do it there, not here.
5. After lumap is killed, helpers can live on (ffplay without `-autoexit`, helpers that watch the parent by its id).

**Where it lives:** crates/lumap-sources/src/live_input/system_sound.rs, crates/lumap-sources/src/live_input/screens/ (win.rs), crates/lumap-sources/src/widget/weather.rs, crates/lumap-sources/src/live_input/actioncam_wifi.rs, the network camera's ffmpeg reader (netcam_ffmpeg.rs), crates/lumap-sources/src/audio/player.rs. The line numbers above are the review's, not rechecked. The window flag belongs in the platform code (`lumap-sources::live_input`), nowhere else. `CREATE_NO_WINDOW` was not found by grep in widget/weather.rs.

**UI/UX:** mostly nothing to see, and that is the point:
- No window ever flashes on the computer's screen or the projector while lumap runs.
- A helper that keeps failing stops after a few tries with growing waits (1 s, 2 s, 4 s ... at most a minute) and the feature that needed it says so where the person looks: "lumap could not start its sound helper. Restart lumap; if it stays, look at the log." The log gets one line per try with the reason.
- Passwords: nothing changes for the person, but a password is never in a file longer than the one call that needs it, and never on a command line.

**Done looks like:** tests with a fake helper that dies at once: at most N starts in a minute, a log line each, a status the UI can show; a test that reads ffmpeg's arguments for a network camera and finds no password; a test that the Wi-Fi temp file is gone right after the call; on Windows CI a test that the weather command carries the no-window flag. CHANGELOG.md, under fixes, in a person's words ("No black window flashes up when the weather is fetched"). A reviewer who did not write it (passwords).

**Split when taken:** 1. Backoff and log for the two helpers. 2. The no-window flag. 3. The two passwords. 4. Orphans.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U1: the network camera's password in ffmpeg's argv is camera-password-off-the-command-line; item 4 points there.
