---
id: every-alphabet-and-emoji
title: Japanese, Arabic, Yoruba and emoji show properly on the wall
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/status/canvas.rs]
depends: [widgets-drawn-for-the-wall]
added: 2026-12-22
---
Letters the built-in font lacks print as boxes. System font fallback and proper shaping; needs a dependency and licence check. Exact numbers, file:line and pictures: library-audit-widgets-2026-12-21.md in the session notes (audit: 2 out of 5; still pictures seen, the UI only read). Wait for widgets-drawn-for-the-wall.

Added 2026-12-22 (to-do review).

What is wanted, in full: words on the wall (widgets, status, now playing, notifications,
what the companion says) are drawn by lumap itself with the built-in Inter font. A song
title in Japanese, a friend's name in Arabic, a Yoruba word with tone marks or any emoji
comes out as empty boxes. Wanted: every letter a person's computer can show, shown on the
wall, with right-to-left text the right way round and joined letters joined.

Where it lives: `crates/lumap-sources/src/status/canvas.rs` draws text with `ab_glyph`
(`Font`, `FontRef`, `PxScale`; one glyph at a time by `with_scale_and_position`), so there is
no shaping and no fallback. The audit file named above is in session notes that are not in
the repository; measure again rather than look for it.

To decide first (a new dependency is a decision, CONTRIBUTING.md): a shaping crate and a way
to find system fonts, both from crates.io and passing `cargo deny`; and whether a fallback
font is bundled (size and licence, OFL as Inter) for a computer that has none. Colour emoji
may need bitmaps: say what was chosen and what still prints as a box.

UI/UX: nothing to switch on; it just works. Where a letter still cannot be drawn, show the
font's own "missing" box, never drop the letter. Text keeps its size and line height when a
fallback font steps in. Right-to-left lines are right-aligned inside their widget. The editor
itself (egui) has the same gap: say in the PR whether it is covered or left for a task of
its own.

Done looks like: a test draws one line each of Japanese, Arabic, Yoruba with tone marks and
three emoji through the widget's real draw path and finds ink where today there are boxes
(compare with a picture of the box); an Arabic word's letters are joined and run right to
left; frame time for a wall of widgets stays inside 8 ms (`crates/lumap-session/src/pace.rs`);
`docs/design/widgets.md` says which scripts are covered; `CHANGELOG.md` line; licences listed
by `cargo xtask licences`.

Size: one change once the dependency is chosen; waits for `widgets-drawn-for-the-wall`.

## Docs & ADRs to update

docs/design/widgets.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs widgets-drawn-for-the-wall; added to depends.
