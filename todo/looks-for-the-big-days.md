---
id: looks-for-the-big-days
title: Looks for Halloween, Christmas, New Year and a birthday with a name
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/seasonal.rs, crates/lumap-core/src/looks.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5; notes file library-audit-looks-2026-12-21.md has the maths for the ten worst). Missing: eyes or a hand on the glass, snow and fireworks on the bar, a door that opens onto somewhere else, a bookshelf that hides a room, a birthday with a name.

## Docs & ADRs to update

docs/design/looks.md or the page that lists the looks, then cargo xtask docs.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/big-days at f3ec0301 in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example big_days_sheet), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Only the three Christmas looks exist in Rust (winter window, tree, fireside; fireside never seen). New Year, birthday and Halloween are Python drafts only. site/index.html says 59 looks; with these it is 62. The new field own on SourceKind::Generator touches about 20 files.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, lumap-todos): 2026-12-22 later: the three Christmas looks (Winter window, Christmas tree, Fireside) are finished to look at on refs/heads/todo/big-days 75e31813 (example removed; tests, clippy and the app's build never run). The lead looked at fireside-wide, christmas-tree-door and winter-window-wide-moments: all three good. NOT merged because of cost: median frame 48 ms window, 44 ms tree, 114 ms fireside at 969x535 on a loaded PC, against 8 ms; the first frame took 0.4 to 2.7 s. Untried cuts: SIDE in big_days/mod.rs 720 to 480 (about 2.2 times cheaper), drawing at 30 frames a second, or drawing on the graphics card (the real fix). To merge: run cargo xtask docs and change 59 looks to 62 in site/index.html. New Year, birthday and Halloween exist only as unrendered Python drafts in a temporary folder that may be gone. Pictures: Downloads/lumap visuals/big-days.
