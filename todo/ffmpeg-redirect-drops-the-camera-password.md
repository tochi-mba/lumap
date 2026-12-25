---
id: ffmpeg-redirect-drops-the-camera-password
title: Check on a real ffmpeg that a camera redirect to another host carries no password
status: open
priority: 2
area: camera
files: [crates/lumap-sources/src/live_input/camera/netcam.rs]
depends: [camera-password-off-the-command-line]
added: 2026-12-21
---
Left from camera-password-only-to-its-camera (2026-12-21). On the ffmpeg path (RTSP, HTTPS) the password rides in the URL's userinfo; the code relies on ffmpeg dropping it when the camera answers with an absolute Location on another host. Needs a run against the bundled ffmpeg with two loopback listeners. Find cameras accepts private address ranges rather than this computer's actual networks, because lumap-sources cannot see lumap-control's interface list.

Added 2026-12-22 (to-do review).

Where it lives: `crates/lumap-sources/src/live_input/camera/netcam.rs` (the comment "Checked
as written, before the userinfo is stripped"); the ffmpeg reader is
`crates/lumap-sources/src/live_input/camera/ffmpeg.rs`. The networks of this machine are
listed in `lumap-control::platform` (`nics.rs` for the links), which `lumap-sources` cannot
see.

Two things are in this file; they are one change each:
1. The check. A test (needing ffmpeg, as the video tests do, under `LUMAP_REQUIRE_FFMPEG`)
   starts two listeners on loopback, the first answering 302 with an absolute Location on
   the second, runs the bundled ffmpeg the way lumap does with a password in the URL, and
   asserts the second listener received no Authorization header and no userinfo. If it does
   receive one, lumap must follow redirects itself or refuse them, and say "This camera sent
   lumap to another address. For safety the password was not sent there."
2. "Find cameras" asks for this computer's real networks (handed in from the app, which can
   see both crates) rather than accepting every private range.

UI/UX: for 1, nothing unless the check fails; then the sentence above on the camera card
with a next step ("Type the camera's final address"). For 2, nothing a person sees.
Security: a reviewer who did not write it reads this change (CONTRIBUTING.md).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U1: same password, same ffmpeg call as camera-password-off-the-command-line; added to depends so the two are not built at once.
