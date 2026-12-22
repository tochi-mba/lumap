---
id: autosave-failing-does-not-retry-every-frame
title: Autosave: a folder that cannot be written is tried again in a while, not every frame
status: open
priority: 1
area: session
files: [crates/lumap-session/src/autosave.rs, crates/lumap-session/src/state/session.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. A failed autosave is retried every frame on the draw thread because mark_saved only runs on success (session.rs 315, autosave.rs 335); a read-only folder or a full disk pins the status line and floods the log. Save does not retry a file held by OneDrive or antivirus (lumap-core project/mod.rs 466). Done: backoff (5 s doubling to 5 min), one notice with 'Save somewhere else', autosave falls back to the settings folder, a save retries a sharing violation three times; tests with a read-only folder. See files-written-off-the-draw-thread.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `mark_saved` is in `crates/lumap-session/src/autosave.rs`
(about line 344) and is called on success only; the caller is in
`crates/lumap-session/src/state/session.rs`; saving a show is in
`crates/lumap-core/src/project/mod.rs`; the settings folder comes from
`crates/lumap-session/src/folders.rs`. `files-written-off-the-draw-thread` is on the list
and moves the same writes to a thread: agree with whoever holds it who goes first.

Done looks like, added:
- A test with a folder that cannot be written (the real file system, a temp folder made
  read-only) steps the editor through 10 minutes of frames and counts the write attempts:
  5 s, 10 s, 20 s ... up to once in 5 min, and one notice, not one a frame.
- The same test finds the autosave in the settings folder, and `autosave::recoverable`
  finds it there after a restart.
- A save that meets a sharing violation is tried three times over about a second, then
  fails with words. Platform code for telling a sharing violation apart goes in one of the
  three platform modules, not in core.
- A UI test in `ui_tests/autosave_tests.rs` sees the notice and presses *Save somewhere
  else*.

UI/UX:
- One notice, in the status line and as a card that stays until answered, not a pop-up
  each time: "lumap cannot save a safety copy next to your show: the folder cannot be
  written (or the disk is full). Your work is still open. The safety copy is now kept in
  lumap's own folder." Buttons: *Save somewhere else...* and *Try again*.
- When it works again the notice goes by itself and the status line says "Safety copy
  saved".
- Save (Ctrl+S) that fails says which file and why in plain words, and what to do: "The
  file is in use by another program (often OneDrive). Wait a moment and press Save again,
  or save somewhere else."
- In a show: no card over the lock bar's controls; a small mark on the status line only,
  and the notice waits until the show ends. Blackout and GO are not slowed by it: the
  retry must not run on the draw thread for longer than a frame.
- The log gets one line when it starts failing, one when the wait doubles to its longest,
  and one when it recovers.
- Docs: `docs/get-started/files.md`, `docs/reference/troubleshooting.md`; CHANGELOG under
  Fixed.

Size: one change. A reviewer reads it: it writes a person's files.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
