---
id: first-light-one-display-and-going-back
title: First light: works when the projector is the only display, and Back does not cost a scan
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/first_light.rs, crates/lumap-app/src/editor/panels/first_light/words.rs, crates/lumap-app/src/editor/panels/first_light/card.rs, crates/lumap-session/src/first_light/mod.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. With the projector as the only display first light says 'Plug in your projector' (first_light.rs 87, words.rs 84); the only other way is the practice wall. Back or Escape on the Pick page returns to Look and the only way forward is a new one-minute scan (first_light/mod.rs 84, 459, 508). A bright room gets the title 'Turn the camera a little' (words.rs 191); a failed scan can show an unrelated status line or an empty reason (first_light.rs 262, words.rs 120). The laptop's lid camera counts as a camera; the warm light can land on the laptop's screen; one Escape can end the run on the practice path; the 'camera wakes up' page has no time limit; help shows a QR code instead of the guide. Done: one display is offered 'This screen is my projector' with a 10 s keep-or-revert; Back keeps the scan; each failure has its own title and next step; a UI test per case.

Added 2026-12-22 (to-do review).

Where it lives (seen by grep): the words are in `crates/lumap-app/src/editor/panels/first_light/words.rs` ("Plug in
your projector", "Turn the camera a little", "This is the practice wall. Plug in a projector
any time.") and `card.rs` ("Plug in your projector, or go on without one."); the pages are
`crates/lumap-app/src/editor/panels/first_light/{pick,room,fit}.rs` and `crates/lumap-app/src/editor/first_light.rs`; the steps are in
`crates/lumap-session/src/first_light/mod.rs`; the tests that click through are `crates/lumap-app/src/editor/ui_tests/first_light_tests.rs`.
"This screen is my projector" is not in the code yet.

UI/UX (first light is the first thing a new person meets, so every word counts):
- One display only: the page offers two big choices, "This screen is my projector" and "Try
  it on the practice wall". The first shows the picture full screen with "Do you see this on
  your wall? Keep / Go back", and goes back by itself after 10 s if nothing is pressed, so a
  person is never left with a screen they cannot read. Esc goes back at once.
- Back from the Pick page keeps the scan: "Back" returns to Look with a button "Use the scan
  I have" beside "Scan again".
- Each failure has its own title and one next step. A bright room: "The room is too bright
  for the camera" / "Close the curtains or switch off a lamp, then press Look again." A
  failed scan never shows an empty reason or a line about something else.
- The laptop's own lid camera is offered last and marked "This laptop's camera (it faces
  you, not the wall)". The warm light must land on the projector, never on the laptop screen.
- One Escape never ends first light on the practice path: it asks "Leave the set-up? You can
  come back from the start page." with "Leave" and "Stay".
- "The camera is waking up" gives up after 20 s with "The camera did not answer" and the
  choices "Try again" and "Pick another camera".
- Help opens the guide page (`docs/get-started/first-light.md`) in the browser; the QR code
  is for the phone camera only.
- Every button here has an accessible name and can be reached by Tab; Enter presses the main
  one. Nothing of first light is drawn on a projector that is running a show.

Done looks like, added: one UI test per case in `first_light_tests.rs` (one display and Keep;
one display and the 10 s return; Back keeps the scan; bright room; failed scan with its
reason; the wake time limit; Escape asks).

Split when taken: one display with keep-or-revert; Back keeps the scan; the failure words
and the time limit.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
