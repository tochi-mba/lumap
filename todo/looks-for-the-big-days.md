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

## Added 2026-12-22 (todo review: what is wanted in full, where it lives, UI/UX, done; read from the code, not run)

What is wanted, as a list a new session can act on. New looks for the days people decorate
for:
- Halloween: eyes that open in the dark, or a hand on the glass;
- Christmas: snow and a tree (the three written on the branch are "Winter window",
  "Christmas tree" and "Fireside");
- New Year: fireworks that go off on the bar;
- a door that opens onto somewhere else, and a bookshelf that hides a room;
- a birthday look that shows a name.

Where it lives. `crates/lumap-sources/src/generator/seasonal.rs`, and for each new look the
kind, the label and the `Look` entry (`crates/lumap-core/src/project/source_types.rs`,
`generators.rs`, `crates/lumap-core/src/looks.rs`). The search already knows "christmas" and
"halloween" (`SEARCH_HINT` in `crates/lumap-app/src/editor/panels/steps/content_looks.rs`,
the lists in `crates/lumap-core/src/looks/occasions.rs`): each new look goes into its list.
The birthday's name needs a text on a look, which is `looks-short-text` (not built). The
branch in the notes below is on the owner's computer and cannot be reached from here.

UI/UX.
- Where: Design workspace, Library tab, "Looks", category "Seasonal", and by typing
  "christmas", "halloween", "new year" or "birthday" in the Library's search.
- The birthday look has a field "Name" under the look's own label in the inspector; empty
  shows "Happy birthday" alone; a name too long to read is refused with a sentence that says
  how many letters fit.
- Halloween: no jump scare by default. A look that startles says so in its blurb, and
  nothing in it flashes.
- One click puts a look on the chosen surface, Undo takes it off; during a show it is content
  like any look.
- Words to update: `docs/design/looks.md`, the count "59 looks" there and in
  `site/index.html` (62 with the three Christmas looks), `cargo xtask docs`, `CHANGELOG.md`.

Safety and cost. Fireworks are the risk: bursts on the bar must stay under three flashes a
second over a quarter of the picture (the flash test runs over every kind) and never fill the
surface with white. The second note below is the blocker: the three Christmas looks took 44
to 114 ms a frame against a target of 8. They are not done until `generator_costs` in release
shows them near the other looks and `no_generator_costs_many_times_what_the_others_do` is
green; the cuts named in that note are where to start.

Done looks like: for each look, a UI test in
`crates/lumap-app/src/editor/ui_tests/looks_tests.rs` clicks its tile and finds it on the
surface; a search for the day finds it; the flash and wall tests pass; the cost is stated; the
sheet from `render_look_previews` was looked at.

Split when taken.
1. The three Christmas looks, made cheap enough, merged.
2. New Year fireworks on the bar.
3. Halloween.
4. The birthday with a name (after `looks-short-text`).
5. The door that opens onto somewhere else and the bookshelf that hides a room: these are
   not for one day of the year; ask the owner whether they belong here or in a to-do of their
   own.

## Docs & ADRs to update

docs/design/looks.md or the page that lists the looks, then cargo xtask docs.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/big-days at f3ec0301 in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example big_days_sheet), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Only the three Christmas looks exist in Rust (winter window, tree, fireside; fireside never seen). New Year, birthday and Halloween are Python drafts only. site/index.html says 59 looks; with these it is 62. The new field own on SourceKind::Generator touches about 20 files.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, lumap-todos): 2026-12-22 later: the three Christmas looks (Winter window, Christmas tree, Fireside) are finished to look at on refs/heads/todo/big-days 75e31813 (example removed; tests, clippy and the app's build never run). The lead looked at fireside-wide, christmas-tree-door and winter-window-wide-moments: all three good. NOT merged because of cost: median frame 48 ms window, 44 ms tree, 114 ms fireside at 969x535 on a loaded PC, against 8 ms; the first frame took 0.4 to 2.7 s. Untried cuts: SIDE in big_days/mod.rs 720 to 480 (about 2.2 times cheaper), drawing at 30 frames a second, or drawing on the graphics card (the real fix). To merge: run cargo xtask docs and change 59 looks to 62 in site/index.html. New Year, birthday and Halloween exist only as unrendered Python drafts in a temporary folder that may be gone. Pictures: Downloads/lumap visuals/big-days.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
