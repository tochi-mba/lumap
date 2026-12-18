---
id: phone-page-is-a-camera
title: A phone becomes the camera by scanning a code, with a still mode for scans
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/stream.rs, crates/lumap-session/src/scan/session_tick.rs]
depends: []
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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
