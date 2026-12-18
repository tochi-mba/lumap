---
id: widget-tonights-records
title: New widget: Tonight's records, every song played becomes a spine on the shelf
status: open
priority: 3
area: library
files: [crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: []
added: 2026-12-15
---

Pitch: Every song you play tonight ends up as a record on your real shelf, a coloured spine among
the others, until by two in the morning the shelf is full of the evening.

The moment: Skip a song, and its record tips over and slides off the end of the shelf.

How it works: The song playing stands half pulled out, and light climbs its spine as it plays.
When it ends it is pushed in, the row leans over, and the next slides out. A spine is as wide as
the song is long (about 24 pixels for three minutes) and takes the cover's main colour. Second
thing: the row leans like real records until there are enough to hold each other up. The spines
hop slightly on the beat. A controller or the phone can walk along the row, and the one picked
shows its title large. No music: the shelf stays as it is. No people needed. No scan: the
surface's bottom edge.

What a guest sees: A record collection that grew while they were here, with their song in it.

Where the information comes from: Windows' media session, which lumap reads now: title, artist,
length and cover. The list is made by lumap as the night goes on; nothing from before lumap
started is known.

Private: What you listened to. A song played in a web browser is a plain grey spine with no title,
since that title can be anything. Titles show only for the song playing and one you pick. Never on
the wall: the app, or the cover itself. The list is forgotten when lumap closes unless you press
*Keep this night*.

Missing or stale: No media session (or not Windows): no new records, and the inspector says why. A
song with no length gets a standard spine.

Settings: *Record height* 100 to 240 pixels, default 160; *Show the playing title*, default on;
*Clear the shelf at* (an hour, default 12:00); *Include browsers*, default off.

Built from: `Track` in `live_input/now_playing.rs`, `TrackInfo` in `widget/live.rs`, the
main-colour finder `palette` and `gamut_clamp` in `live_input/notice_colour.rs`, `Rail`.

Hard part: Dark covers make spines nobody can see. Lift every colour to one lightness, as the
notification banner does for app colours, and let 6 pixels of wall between spines do the
separating. When the shelf is full, go to the next ledge, then close the oldest up.

Done when: A fake session of five songs with one skipped after twenty seconds leaves four spines
and one fall; a browser track's title is nowhere in the state or the frame.

Size: medium. Wow: 4

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
