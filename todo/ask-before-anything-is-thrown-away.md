---
id: ask-before-anything-is-thrown-away
title: One question stands in front of everything that replaces a show or deletes a room
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/frame_actions.rs, crates/lumap-app/src/editor/playlist.rs, crates/lumap-app/src/editor/panels/start.rs, crates/lumap-session/src/mappings.rs, crates/lumap-app/src/editor/mod.rs, crates/lumap-session/src/state/control.rs, crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/dialogs.rs, crates/lumap-app/src/editor/panels/confirm_delete.rs]
depends: []
added: 2026-12-15
---
Checked a second time in the code by the session that keeps this list.

What is wrong: **The welcome page throws away an unsaved show without asking.** Menu > Home, then
a saved spot, or "One projector only" and the demo: `self.editor` is replaced with no question,
undo included (`frame_actions.rs:299-316` and `549-577`). New, Open and Close do ask. The opposite
fault sits beside it: with unsaved work, plain "Start from the demo" does nothing but close the
page (`554-558`). A playing **Show playlist** also replaces an edited show without asking
(`editor/playlist.rs:205-222`). *Fix:* send all of them through `request(Pending::...)` (this
task).

What is wrong: **The small x on a saved room deletes it and its scan from the disk, at once.**
`panels/start.rs:377-388`, `frame_actions.rs:317-326`, `mappings.rs:287-298` (`remove_dir_all`).
No question, no undo. The same x one card lower, on Recent shows, only tidies the list
(`start.rs:428-439`). *Fix:* ask by name, use the recycle bin, and make the two look different
(this task).

What is wrong: **The window's X ends a saved show on the spot.** Leaving show mode takes Escape
twice. The X or Alt+F4 takes one press: `handle_close_request` (`editor/mod.rs:586-597`) looks at
unsaved changes, never at `show_mode`; otherwise only a recording holds it. *Fix:* this task.

What is wrong: **A saved spot that fails to load switches off the phone remote, OSC and MIDI.**
`frame_actions.rs:301-303` moves the services into the new show before it knows the spot loads;
`adopt_services` takes them (`state/control.rs:184-192`). On failure the old show stays without
them. *Fix:* apply the spot first, adopt after.

The plan: Ask before anything is thrown away.

What: one gate in front of everything that replaces a show or deletes a room. Why: three clicks on
the welcome page can destroy work today. How: add `Pending::StartFromSpot(path)`,
`Pending::Demo(count)`, `Pending::Playlist` and send them through `request`. Apply the spot before
`adopt_services`. Deleting a room goes to the recycle bin (`trash`, MIT) after a small sheet:
"Delete the room 'Bedroom' and its scan?" **Delete the room** / **Keep it**. Recent shows' x
becomes "Hide". While live, the X asks for a second press within three seconds, like Escape: "The
show is running. Close again to stop it." Files: `frame_actions.rs`, `editor/{mod,playlist}.rs`,
`panels/{start,shell,dialogs,confirm_delete}.rs`, `mappings.rs`. Needs: the `trash` crate, or a
`deleted` folder of our own that is emptied after 30 days. Risk and fallback: too many questions,
so ask only with unsaved work; with `yesterdays-show`, replace the question by "Kept in Earlier
versions". Done when: tests show that each path with an unsaved show asks, and that a failed spot
leaves the phone remote running. Size: small. Value 5. Sure 5.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.
