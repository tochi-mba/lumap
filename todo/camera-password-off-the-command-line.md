---
id: camera-password-off-the-command-line
title: A camera's password is not on ffmpeg's command line
status: open
priority: 1
area: security
files: [crates/lumap-sources/src/live_input/camera/remembered.rs]
depends: []
added: 2026-12-22
---
From the review of 2026-12-22. Other programs of the same user can read ffmpeg's command line, and with it a network camera's password. RTSP has no header option. Try a list on stdin or a small local proxy for HTTP cameras; both need a real camera. Also: ffmpeg does not check https certificates by default, an rtsps redirect or one after login is still followed, and calls to the password store have no time limit.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): the password store is
`crates/lumap-sources/src/live_input/camera/remembered.rs` (`save`, `load`, `forget`); the
stream URL and its credentials are in `netcam.rs` beside it (`set_stream_credentials`, "a
canonical stream URL without embedded password"); ffmpeg is started from
`crates/lumap-sources/src/video/` and the camera modules. The card that asks for the
password is `crates/lumap-app/src/editor/panels/steps/camera_password.rs`.

This is four separate things. Only the last two can be built and tested without a real
camera:
1. the password on ffmpeg's command line (needs a real RTSP and a real HTTP camera to
   prove a cure; an agent writes the code and a try-out card, never a claim);
2. https certificates are not checked;
3. a redirect to another host, or after login, is followed;
4. calls to the password store have no time limit.

Done looks like:
- 4: a test with a fake store that never answers: the camera card stays usable and says
  "The password store did not answer" within a stated time (2 s).
- 3: a test with a fake server that redirects to another host: the password is not sent
  there, and the card says so.
- 2: a decision, written down: home cameras have self-signed certificates, so checking
  them all would break most. Proposed: remember the certificate first seen for a camera
  and warn when it changes.
- 1: a test that the list of arguments given to the process spawner holds no password for
  an HTTP camera (through the fake spawner), and a try-out card for RTSP.

UI/UX:
- Nothing changes for a camera that works. No new setting.
- New words, each with a next step: "This camera now shows a different identity than
  before. If you did not change it, do not go on." with *Use it anyway* and *Stop*; "The
  camera sent lumap to another address, so the password was not sent." with *Show the
  address*.
- Where RTSP's password cannot be kept off the command line, say so honestly in the guide
  ("other programs you run can read it while the camera is on") rather than promise.
- The password is never shown in a message, the log, the flight recorder or a report: a
  test greps them after a failed login.
- Docs: `docs/rig/action-camera.md`; CHANGELOG under Security.

Split when taken: 1. the time limit and the redirect rule; 2. remembered certificates;
3. the command line, HTTP first, then RTSP with the try-out card. A reviewer reads each.

## Docs & ADRs to update

- docs/rig/action-camera.md, where the password is explained.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U1: this to-do owns the camera password on ffmpeg's command line; helpers-back-off-and-hide item 4 and ffmpeg-redirect-drops-the-camera-password point here.
