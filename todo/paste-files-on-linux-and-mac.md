---
id: paste-files-on-linux-and-mac
title: Pasting a copied picture or film works on Linux and the Mac too
status: open
priority: 3
area: sources
files: [crates/lumap-sources/src/live_input/clipboard.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `clipboard.rs` reads copied files and pictures through Windows only. Elsewhere the answer is "Pasting a picture works on Windows only for now. Drag the file onto a surface instead."

**What a person meets.** On Linux Ctrl+V on a surface gives that sentence and no picture.

**Done looks like.** Copied files, then a copied picture, are read on Linux (X11 and Wayland) and on the Mac, behind the same function, with files winning over a picture as on Windows. What cannot be read keeps a sentence that says what to do. Tests feed the parser what each system prints; a real paste is checked by hand on each.

**UI/UX.** No new control. The refusal names the reason, not the system, wherever a reason is known. Nothing on the wall changes until the paste is done; one undo step takes it back. The phone does not change.

**Owner decision.** none of D1 to D14 binds it; the Mac is not released yet, so Linux comes first.

**Split when taken.** 1. Linux. 2. The Mac.

## Docs & ADRs to update

- `docs/design/media.md`, `docs/platforms.json` (then `cargo xtask platforms`).
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, worktree-agent-a72870d8dd39c19b2): Written 2026-12-22, not built or run: see docs/plans/untested/paste-files-on-linux-and-mac.md
