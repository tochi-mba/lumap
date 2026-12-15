---
id: nothing-lost-while-live
title: Nothing is lost while live: unsaved edits are kept first and always offered back
status: open
priority: 1
area: app
files: [crates/lumap-session/src/state/keep.rs, crates/lumap-session/src/autosave.rs, crates/lumap-app/src/editor/mod.rs, crates/lumap-session/src/state/ambient_room.rs, crates/lumap-app/src/editor/panels/golive.rs, crates/lumap-session/src/state/readiness.rs, crates/lumap-session/src/settings.rs, crates/lumap-session/src/state/session.rs, crates/lumap-session/src/state/control.rs]
depends: []
added: 2026-12-15
---
Checked a second time in the code by the session that keeps this list. Finish
todo/autosave-not-offered-after-clean-close.md with this, or before it.

What is wrong: **One live change makes lumap hide your unsaved edits.** Edit, do not save, go
live, turn a brightness from the phone. Two seconds later `write_kept` (`state/keep.rs:97-150`)
patches and saves the show file, so the file is newer than the autosave. `autosave.rs:25-37
recoverable` offers only an autosave that is newer. If the power, lumap or the graphics card fails
before you leave show mode, the edits are on the disk and never offered. The graphics restart uses
the same test (`editor/mod.rs:112-121`) and then says the show is back. *Fix:* apply the same
patches to the autosave straight after the show file, save the autosave on going live, and compare
contents instead of clocks (this task).

What is wrong: **Saying no to an untitled autosave does not delete it.** `discard_recovery`
(`session.rs:214-220`) deletes only when the show has a name, so the question comes back at every
start. This is a second cause for `todo/autosave-not-offered-after-clean-close`; add it there. A
titled show's "Quit without saving" leaves its autosave too.

What is wrong: **Smaller ones.**
- A never-saved show does not come back after a graphics restart (`mod.rs:124-131`).
- The ambient room file is written unsafely (`state/ambient_room.rs:122-129`) and is not kept
  after the demo or a saved spot, because only New and Open pass it on (`mod.rs:549, 562`).
- "Place on free displays" in the go-live sheet assumes the editor is on the first display
  (`golive.rs:197`, `readiness.rs:318-338`), so it can cover the editor.
- A settings file that cannot be read becomes the defaults without a word and is then saved over
  (`settings.rs:478-483`): recent shows are gone.
- "Rig" is ticked because the demo has two projectors (`readiness.rs:26`), so a first-timer with
  nothing plugged in lands in Design.

The plan: Nothing is lost while live.

What: going live keeps your work first, and a failure during a show always offers it back. Why:
today a crash in a show can hide hours of edits. How: `enter_show_mode` writes the autosave if the
show is unsaved. `write_kept` patches the show file and then, if an autosave exists, the autosave
with the same patches. `recoverable` loads both and offers the autosave when the two shows differ,
whatever the clocks say. Write files on a thread: take a copy on the draw thread, flush on the
other. `discard_recovery` also deletes the draft. The untitled show resumes from the draft after a
graphics restart. Write the ambient room file the way shows are written, and pass `room_file` on
in `adopt_services`. Say "Kept, not saved yet" instead of "unsaved", and drop "autosave needs a
file". An unreadable settings file is renamed to `settings.bad.toml` and said once. Files:
`lumap-session/src/{autosave,settings}.rs`, `state/{session,keep,ambient_room,control}.rs`,
`lumap-app/src/editor/mod.rs`. Needs: nothing. Risk and fallback: an autosave identical to the
show is deleted quietly, so the question does not come up for nothing. Done when: a test edits,
goes live, changes a brightness, kills the editor without closing, opens, and is offered the edit
**and** the brightness. Size: small. Value 5. Sure 5.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.
