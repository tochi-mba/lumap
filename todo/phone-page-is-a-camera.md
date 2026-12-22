---
id: phone-page-is-a-camera
title: A phone becomes the camera by scanning a code, with a still mode for scans
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/stream.rs, crates/lumap-session/src/scan/session_tick.rs]
depends: [remote-phones-stay-awake-and-talk]
added: 2026-12-15
---
One page and one listener for both uses: the live picture (proposal 'Use my phone' of the camera
audit: JPEGs posted one at a time, newest wins, 15 a second, a Camera link that can do nothing
else) and the scan mode below. The page shows the dots of aim-a-camera-by-the-wall over its own
picture. The same upload door also serves film-it-with-the-phone and the one extra look of
one-more-look-only-when-it-helps: build it once, with sizes checked and the 64 KB limit of the
remote left as it is.

The plan: lumap's camera page on the phone.

What: The user opens a lumap page on the phone; lumap then asks it for a photo of each pattern by
number, and for a few full-size stills. Why: It removes the video stream, and with it most of the
lag and compression. A 12-megapixel still is 3.15 times finer across than 1280 pixels, so one
camera pixel is about one projector pixel. On Android the exposure, ISO and focus can be locked,
which removes the problem behind `one-exposure-for-all-photos`. How: The cameras audit (its proposal 6) already plans
a "Camera" link whose page posts 1280x720 pictures, newest first. Build that one page, and add a
scan mode to it: the page listens on the event stream that exists. lumap shows pattern k and sends
"shoot k". The page waits for two new video frames, draws one, and posts it as a JPEG tagged k.
After the stripes it takes stills of room light, white and one dim step, plus the four coarsest
pairs, so a still can be matched to the video frame (its crop differs) by a homography fitted on
decoded positions. Along with them it sends the gravity vector, the track's settings and the photo
size. On iPhone ask `takePhoto` for an explicit width, or the smallest size comes back. On Android
`takePhoto` rebuilds the camera session, so take all stills together at the end. Everything stays
on the local network. Files: those of the audit's proposal 6 (`phonecam.rs`, `camera_in.rs`,
`phone-camera.{html,js}`, `roles.rs`), plus `crates/lumap-control/src/web/stream.rs`,
`crates/lumap-session/src/scan/session_tick.rs`, tests in `tests/remote/`. Needs: the audit's
proposal 6, and the secure-page check in `todo/remote-phones-stay-awake-and-talk.md` **first**.
Gives up-direction to within about 1.5 degrees to the stages that level and square surfaces: a
hint, never a measurement. Risk and fallback: the certificate may stop it on iPhone. Then offer
one still through the phone's own camera button, or stay with the webcam. Exposure cannot be
locked on iPhone, so 1 is still needed. The phone must stand still and its screen stay on. The
webcam path stays the default until this one has proved itself. Done when: a test page posting
numbered pictures completes a scan with no wrong number. On the wall: the same room through the
page reads at least twice as many points on 4 px stripes as through the webcam, on one Android
phone and one iPhone. Size: large. Value: 5. Sure: 2 for iPhone, 4 for Android.

Read from the code on 2026-12-15, not run on the rig: line numbers may have moved.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `phonecam.rs`, `camera_in.rs` and
`phone-camera.{html,js}` do not exist yet (not found by grep for `phonecam` or `phone-camera`
under crates/): they are new. What exists: the one event stream
`crates/lumap-control/src/web/stream.rs`, the roles in `web/roles.rs`, the upload door for
photos `web/photo_upload.rs` (the model for sizes and limits), the page tests in
`tests/remote/` (`harness.mjs`), and the Rig card that today explains phone webcams,
`crates/lumap-app/src/editor/panels/steps/phone_camera.rs` (its button is "Use my phone", its
heading "Turn a phone into a camera that sees the wall:").

UI/UX:
- Where: Rig, the camera card, the button "Use my phone" that is already there. It shows a
  code to scan and one line: "Scan this with your phone's camera. Stand the phone where it sees
  the whole wall." The same choice is in "+ Add camera". No app to install; say so.
- On the phone: one page, the camera's picture full width, the aiming dots over it, and one
  status line in plain words: "Connected. Keep the phone still and its screen on." During a
  scan: "Taking photo 12 of 46". At the end: "Done. You can pick the phone up."
- Likely mistakes, each with a next step: the phone asks for camera permission and the person
  says no ("lumap cannot see through this phone. Allow the camera in the browser, then tap Try
  again"); the certificate warning on iPhone ("Your phone will warn about this page once. Tap
  Show details, then Visit this website"); the phone sleeps or the page is closed mid-scan (the
  scan sheet on the computer says "The phone stopped answering. Wake it and press Carry on", and
  the scan waits, it does not fail); the phone is on another Wi-Fi ("The phone cannot reach this
  computer. Put both on the same Wi-Fi").
- The Camera link can do nothing but send pictures: no faders, no blackout. Ending it is one
  button on the Rig card, "Stop using this phone", and the picture stops at once.
- Privacy line on both sides: "Pictures go only to this computer. Nothing is kept unless you
  record."
- For an expert: the card shows the picture size and the measured lag in ms.
- Live show: the phone page keeps sending during a show (recording and room effects use it);
  nothing of the page is ever drawn on the projector; blackout is not affected.
- Accessible names on every control of the page and the card; status lines are `role=status`;
  no state shown by colour alone.
- Guide: `docs/rig/phone-camera.md`, `docs/interactive/phone-remote.md` (the new link kind);
  CHANGELOG line "Use your phone as lumap's camera by scanning a code".

Done looks like, by the real way in: a page test in `tests/remote/` loads the camera page on
the fake DOM, posts numbered pictures and sees a scan finish with no wrong number; a Rust test
in `crates/lumap-control/src/web/` posts an oversized and a wrong-role picture and both are
refused; a UI test (`ui_tests/camera_tests.rs`) clicks "Use my phone" and finds the code and the
line by name.

Split when taken (the task says "large"; one change cannot finish it):
1. The secure-page check of `remote-phones-stay-awake-and-talk` on real phones (it decides
   whether the iPhone path exists).
2. The Camera link and the live picture: role, upload door, newest-wins, the Rig card, page test.
3. The scan mode: "shoot k" on the event stream, tagged JPEGs, the fake-camera scan test.
4. Full-size stills, the homography that matches a still to the video frame, gravity.
5. The try on the rig with one Android phone and one iPhone, and the guide page.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/phone-camera.md` -- phone camera streaming, still capture, orientation, and fallback behavior.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-phone-page-is-a-camera.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs remote-phones-stay-awake-and-talk; added to depends.
