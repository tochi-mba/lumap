---
id: a-full-crowd-cannot-be-faked
title: One phone cannot use up every place in the crowd vote
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/crowd.rs, crates/lumap-control/assets/remote-crowd.js]
depends: []
added: 2026-12-22
---
The cure is written (2026-12-22), not built or run: see
docs/plans/untested/a-full-crowd-cannot-be-faked.md. When all 256 places are taken, a new phone gets
one that was never used, then a quiet one, then one of an address that holds more than its share.

What is left:

- The page tries again by itself. A phone turned away now reads "Your vote did not count. The crowd
  is full for a moment. Try again in a few seconds." and must press again (`vote` in
  `assets/remote-crowd.js`). Watch says the same reason. The exact words are in the untested file.
- The owner sees one line on the remote card, only when it happens: "Many joins came from one phone
  and were held back", with no action needed.

## Docs & ADRs to update

docs/interactive/phone-remote.md ("How many phones") if what a guest sees changes.

Note (2026-12-22, worktree-agent-a45a4355f9ba15857): Written 2026-12-22, not built or run: see docs/plans/untested/a-full-crowd-cannot-be-faked.md
