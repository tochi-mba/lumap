---
id: bundled-tools-provenance
title: The bundled ffmpeg and Python say where they came from and carry their licences
status: open
priority: 1
area: installer
files: [installer/fetch-ffmpeg.ps1]
depends: []
added: 2026-12-20
---
Review 2026-12-20. fetch-ffmpeg.ps1 10-11, 24-25 (commit d9c28235) switched to another GitHub organisation and re-pinned the hash in the same commit: the owner confirms the organisation from BtbN's own page and the script records the link, or it is re-pinned from BtbN/FFmpeg-Builds. The LGPL source offer is two upstream addresses the script itself says get deleted (61-67): attach the source revision to lumap's own release. fetch-python.ps1 bundles 3.12.8 and overwrites its LICENSE.txt with a pointer (13, 36, 50-56) while NOTICE.md 26 says the licence is beside it. Pin spout2-rs =0.1.1 with a note of who read its build script. Remove unused fs4 (lumap-app, lumap-session), tempfile (lumap-render), proptest (lumap-session); two tracked .pyc files; .gitignore lacks dist/, .env*, coverage.json.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

State on 2026-12-22 (from the two notes below): everything an agent could do is done. What
is left is the owner's, and nobody else may close it:
1. Confirm from BtbN's own page that the GitHub organisation `FFmpeg-Builds` is his, and
   have the link written into `installer/fetch-ffmpeg.ps1`; or say "re-pin from
   BtbN/FFmpeg-Builds" and an agent does that (`$Url` and `$Sha256` together).
2. Decide whether lumap's releases carry ffmpeg's source for the pinned build, since
   upstream deletes old builds.
3. Have somebody open the Python 3.12.8 embeddable zip once and see `LICENSE.txt` at its
   root (the installer build fails loudly if it is not there, so a Windows CI run of
   `installer/build.ps1` also answers this).

Done looks like: the link or the re-pin is in `fetch-ffmpeg.ps1` with the date and who
confirmed it; the source decision is one line in `NOTICE.md`; `installer/smoke-test.ps1`
passes on Windows CI. Then delete this file.

No UI: nothing in the app changes. A person meets this only as the licence files in the
installed folder and the lines in `NOTICE.md`. Publishing a release is the owner's to
allow.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-21, claude/lumap-todos-1f7576): 2026-12-21: done in 02455c6e: unused fs4/tempfile/proptest removed, two .pyc files untracked, .gitignore gains dist/, .env*, coverage.json, fetch-python.ps1 keeps Python's own LICENSE.txt (unverified that the 3.12.8 embeddable zip has one at its root: the installer build now fails loudly if not), spout2-rs pinned =0.1.1 (build script of spout2-sys 0.1.1 read by an AI agent, not a person: compiles the vendored Spout2 C++ with cc on Windows MSVC, downloads nothing). LEFT FOR THE OWNER: (1) confirm from BtbN's own page that github.com/FFmpeg-Builds is BtbN's and record the link in fetch-ffmpeg.ps1, or re-pin from BtbN/FFmpeg-Builds; the pin is tag autobuild-2026-10-31-12-59, build ffmpeg-n8.1.3-27-g8dca1586f4-win64-lgpl-shared-8.1, changed in d9c28235 with no evidence of the move in the repo. (2) decide whether to attach the ffmpeg source for n8.1.3-27-g8dca1586f4 and the build scripts to lumap's own releases, since upstream deletes builds. Optional: pin spout2-sys exactly.

Note (2026-12-22, lumap-todos): 2026-12-22: left open on purpose. The owner must confirm that the ffmpeg download (GitHub org FFmpeg-Builds, tag autobuild-2026-10-31-12-59, d9c28235) is BtbN's or re-pin it, and decide whether ffmpeg's source is attached to releases; the Python 3.12.8 embeddable zip's LICENSE.txt is unverified.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D14 decided: the unused Python runtime leaves the installer (wire-or-remove-what-nothing-reads item 3), so this to-do covers ffmpeg and what else stays; the Python LICENSE.txt check falls away once it is gone. Waits on the owner: confirming the ffmpeg build's source and licence, and D4 (the scene art's licence).
