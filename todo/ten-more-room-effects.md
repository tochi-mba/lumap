---
id: ten-more-room-effects
title: Ten more room effects that use the real shape of the room
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
Asked for by the owner on 2026-12-21: ten new room effects, out of the ordinary, each built on what the scan knows of the real room (its edges, faces, depth, corners and things), not generic patterns. Each is reachable where the other room effects are, has its settings, tests and a line in the guide, and never draws along the border of the projector's picture (see beam-border-is-not-a-room-edge).

## Docs & ADRs to update

The room effects page of the guide and docs/design/library.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/ten-room-fx at 62c4d321 in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example wonder_film, features test-sandbox), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. The audits of the older effects are on todo/fx-edges 1ca67ab2, todo/fx-nature 34321f5d (plus an uncommitted room_stage.rs in its worktree), todo/fx-play a40feec1 and the shared kit on todo/fx-kit da67f17b; each needs lumap-session example room_fx_sheets (test-sandbox). Every effect that gains a big moment needs a sentence in crates/lumap-core/src/project/room_moment.rs.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
