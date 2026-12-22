---
id: camera-says-the-truth-about-recording
title: Camera pill: it does not say 'Nothing is recorded' while a scan keeps a photo
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/panels/camera_pill.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-session/src/scan/data.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. 'Nothing is recorded.' (camera_pill.rs 17) is shown during a scan that writes camera.png of the room (scan/data.rs 695). One switch has three names and a scan error shows JSON (live.rs 25). Borrow a Colour contradicts itself in a show. Done: the pill says what is kept and where while a scan runs, with 'Do not keep photos'; one name for the switch; errors in words.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): "Nothing is recorded." is `NOT_RECORDED` in
`crates/lumap-app/src/editor/panels/camera_pill.rs`, beside "Nothing leaves this
computer."; the switch there is *Turn the camera off* / *Turn the camera on again*; the
JSON-looking message is `BUSY` in `crates/lumap-app/src/editor/live.rs` ("The camera is
busy until it is released with {\"do\": \"camera\", \"busy\": false}."); a scan keeps
its photo from `crates/lumap-session/src/scan/data.rs`. The other two names of the switch
and where Borrow a Colour contradicts itself were not found by a quick grep: list them
first (grep the app for "camera" in button labels) and write the list into the pull
request.

Done looks like:
- A UI test in `ui_tests/camera_use_tests.rs` starts a scan with the fake camera and reads
  the pill: it does not say "Nothing is recorded."; it says what is kept and where. After
  the scan it says where the photo is and offers to delete it.
- With *Do not keep photos* on, a scan leaves no camera photo on disk (the test looks in
  the scan's folder), and whatever needs the photo later says so.
- One name for the switch everywhere: a test over the app's labels (as `terms_tests.rs`
  does) fails on the old names.
- No message a person can meet holds braces or a JSON key: the busy message reads "The
  camera is being used by the lab just now" in the app; the developer's wording stays in
  the lab's own replies.
- Borrow a Colour in a show says one thing; a test reads it.

UI/UX:
- Pill words during a scan: "The scan keeps one photo of your room, in this show's folder.
  Nothing leaves this computer." with *Show the photo*, *Do not keep photos*.
- *Do not keep photos* is a switch with its cost said under it: "Without the photo, lumap
  cannot show your room in Wall Sim or find edges again later."
- Deleting kept photos is offered in the same place, asks once ("Delete the 3 photos of
  your room kept with this show?"), and says it cannot be undone.
- Nothing on the wall. In a show the pill is on the laptop only.
- Screen readers hear the pill's change once when a scan starts and when it ends.
- Docs: `docs/rig/camera.md` ("where its pictures go"), `docs/terms.json`; CHANGELOG under
  Fixed. Privacy: a reviewer reads it.

Size: one change; if the list of names turns out long, the renaming is a second one.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
