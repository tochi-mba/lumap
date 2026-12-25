---
id: recording-says-where-and-why
title: Recording: it says where the film is, why it could not start, and closing does not look like a hang
status: open
priority: 2
area: record
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Every 'Record now' says to wake a phone, also with a USB webcam (record/app.rs 385), and the pill says 'waiting for the camera' while encoders are tried for up to 20 s each. An unwritable recordings folder is passed over silently, only logged (recorder/writer.rs 515), and the result names the file, not the folder (writer.rs 120). Closing during a recording is a status line only, up to two minutes, a second click is cancelled again, no 'close now' (record/app.rs 513, 21, 528). A failed automatic recording leaves no pill; the go-live check ignores setlist-ticked shows (readiness.rs 355); no free-space check before a show; the 4 GB limit splits the film across folders once; ffmpeg errors are jargon; /record/active stays on through 'adding the music'. Done: words fit the camera in use; the folder problem is said with Choose another; closing shows a window with progress and 'Close now, keep what there is'; 'Show the film' opens its folder; free space is checked at go-live.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): the app side is
`crates/lumap-app/src/editor/record/app.rs` (words such as "Cannot record: {}", "Finishing the
recording, then closing.", "Adding the show's music to the recording."), the panel
`crates/lumap-app/src/editor/panels/steps/record.rs` ("Record now", "Open recordings folder",
"Record every show by itself", "Films the wall through the camera (R)"), the pill's
"REC waiting for the camera" in `crates/lumap-sources/src/recorder/mod.rs` (199), the writer
`recorder/writer.rs`, the go-live check `crates/lumap-session/src/state/readiness.rs`, UI tests
`ui_tests/record_tests.rs` and `record_show_tests.rs`. The front matter's `files:` is empty:
add these when claiming. Line numbers are from 2026-12-22, read not run.

UI/UX, the exact words wanted:
- Starting, by camera. A phone: "Wake your phone and open its camera app". A USB webcam: no
  such line. While encoders are tried: "Getting ready to record..." and not "waiting for the
  camera" (which sends the person to the wrong place).
- A folder that cannot be written: "lumap cannot save films in <folder> (it is read-only or
  missing)." with two buttons, "Choose another folder" and "Use the folder beside the show".
  Never silent.
- When a film is done: "Saved: <film name>" with "Show the film", which opens its folder with
  the file selected (through `os.rs`, the one place for file-manager launchers).
- Closing during a recording: a small window, not a status line: "Finishing your film: 40 %",
  with "Close now, keep what there is" (the fragmented file plays however it ends) and
  "Cancel". A second click on the window's X does the same as the first, it does not cancel.
- A failed automatic recording leaves a pill that stays until read: "Tonight's show was not
  recorded: <why, in plain words>" with "What to do".
- Before a show (the Go live check), under "Worth a look": "Room for about 50 minutes of film
  on this disk" or, when short, "Only 6 minutes of film fit on this disk. Free some space or
  choose another folder." Shows ticked in the setlist count too.
- ffmpeg's own error text goes to the log; the person reads one of a few plain sentences.
- For an expert and other apps: `/record/active` goes off when filming stops; a second
  address or value says "adding the music" (list it in `docs/reference/osc.md`). `R` stays the
  key.
- Live show: none of these words is ever on the projector; a recording problem never stops or
  dims the show; blackout works (the existing "no flash under blackout" line stays).
- Every button named for the accessibility tree; progress is a number as well as a bar.
- Phone remote: the Show tab's recording line uses the same words.
- Guide: `docs/perform/recording.md`, `docs/reference/troubleshooting.md`; CHANGELOG.

Done looks like, by the real way in: UI tests in `record_tests.rs` that (a) start with a fake
USB webcam and do not find the phone line, (b) point the folder at an unwritable place and
find the sentence and "Choose another folder", (c) close during a recording and find the window
and "Close now, keep what there is", (d) finish a film and find "Show the film"; a readiness
test for the free-space line; an OSC test for `/record/active`.

Split when taken (ten findings): 1. words that fit the camera, and the folder problem; 2. the
closing window; 3. "Show the film", the failed-recording pill and plain ffmpeg errors; 4. free
space and setlist shows in the Go live check; 5. the 4 GB split and `/record/active`.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
