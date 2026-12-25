---
id: a-sent-shows-widget-files-ask-first
title: A show someone sent asks before a widget puts a local file on the wall
status: open
priority: 2
area: session
files: [crates/lumap-sources/src/widget/files.rs]
depends: []
added: 2026-12-21
---
Owner's decision needed. A sent show can point a To-do, Day agenda or Kinetic lyrics widget at any local text file (.. and symlinks allowed) and it is on the wall, and readable by MCP and the lab, with nothing asked. Options: a tick per widget file in the consents book like camera and internet; or only files beside the show. Found by the review of the owner-only widget path change, 2026-12-21.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): widget files are read in
`crates/lumap-sources/src/widget/files.rs` (`read_text`, `load_photo`, `regular_file`); the
consents book is `crates/lumap-session/src/consents.rs` and `consents/pending.rs`; what a
show may switch on by itself is decided in `crates/lumap-session/src/state/consent_keep.rs`.

Blocked on the owner's choice between the two options above. Recommended: both, in this
order. A file beside the show (same folder or below, no `..`, no link leading out) is read
without asking, because it came with the show. Any other file needs a tick on this computer,
kept in the consents book like the camera's.

Done looks like:
- A test opens a show file (the real way in: `Editor::open` on a file on disk) whose To-do
  widget names a text file outside its folder: the widget draws its empty state, nothing of
  the file is in the frame, and `GET` of the lab's and MCP's view of the widget holds
  nothing of it.
- The same with `..` in the path and with a symlink that leads out.
- After the tick, the file shows; saving and reopening keeps the tick for that file on this
  computer only; the same show on another computer asks again.
- A UI test finds the question by its words and presses each answer.

UI/UX:
- Where: on the widget's own settings, a line in place of the text: "This show wants to put
  a file from this computer on the wall: Documents, todo.txt. Show it?" with *Show it* and
  *Not this one*. The same line is in the list of things a show asked for, where camera and
  internet are. Never a pop-up at opening: the show opens, the widget waits.
- The path is said as a person would say it (last two folders and the name), with the full
  path in the hover text and copyable.
- On the wall while it waits: the widget's quiet empty state, never the path and never a
  warning. In a show nothing is asked; the widget stays empty and the owner's status line
  says why.
- *Not this one* is remembered; it can be turned on later in the same place. Taking the tick
  away clears the file from the wall at once.
- Accessible names on both buttons include the file's name.
- Docs: `docs/design/widgets.md`, the consents paragraph of `docs/rig/camera.md`,
  `docs/developers/mcp.md` if what MCP can read changes; CHANGELOG under Security.

A reviewer who did not write it reads this change: it decides what a sent file may show.

## Docs & ADRs to update
docs/design/widgets.md, docs/rig/camera.md (consents).

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D12 decided: a program (MCP, the lab, an SDK client) is not a person and cannot give the yes this to-do adds; only the owner at lumap can. Which of the two options (a tick per widget file, or only files beside the show) is still open.
