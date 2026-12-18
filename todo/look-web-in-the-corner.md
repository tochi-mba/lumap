---
id: look-web-in-the-corner
title: New look: Web in the corner, spun thread by thread across a real corner
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Build it on one surface first. The spinner that lives in the room's corners and hums with the
music uses the same web.

Pitch: A spider spins a web across the corner of the real frame, one thread at a time.

The moment: On the bass the whole web trembles, and the spider runs to the middle to see what it
caught.

How it works: Anchor threads fix to the surface's two real edges, then spokes, then the spiral,
over two minutes, always growing from where the spider is. Finished, it sways, and towards dawn
beads of dew gather and glint. After ten minutes it is taken down and the next corner is used.
With music the threads shake with `beat_hit`. With none a breeze moves them.

Settings: who spins (a spider, or only a bead of light for people who hate spiders; default
spider, the dial); how fast (0.5 to 4, default 1); thread tint (default silver blue); Move with
the music (on).

Built from: a baked layer holding the moment each pixel of thread is spun, `off_line` to make it,
the hour part for dew.

Hard part: threads are the thinnest thing here. Draw them two pixels wide in the drawing, use few
of them (5 spokes and 9 turns in the corner), and keep it off surfaces the scan marks soft,
through `thin()` in `autoshow/looks.rs`.

Done when: a test shows threads start on the two edges and never appear ahead of the spider;
renders at 10 s, 60 s and done.

Cost: light. A comparison per pixel in one corner, plus one spider.

Size: small. Wow: 4.

Also asked for as "The Weaver" (creatures 3d), to fold in:

Pitch: A bead-bodied spinner builds a web across a real corner of your room, strand by strand, and
the web hums with the music.

The moment: You walk through the beam, your shadow tears the web, and it comes out from behind the
frame, looks at the hole, and mends it.

How it works: The web hangs from real points: corners, ledge ends and frame edges. Spokes first,
then the spiral, 3 to 4 pixel threads, about five minutes in all. Each thread moves like a plucked
string: long ones swing to the bass, short ones shiver to the treble, and a beat is a pluck. The
spinner is a round bead with six fine legs by default, since many people dislike spiders. It walks
only on its threads or on real edges and waits hidden in the corner when the web is done. A
person's shadow cuts the threads it crosses. At dawn drops of dew hang on the web; during the day
the threads fall slack and by dusk it starts again somewhere else. A moth from *The Moth You Never
See* that blunders in is shaken loose, never eaten. With no scan it uses a corner of the surface.
With no camera nothing tears it.

Hard part: thin lines in a soft part of the picture turn to fog. Choose the corner by `blur_px`,
and widen threads where the projector is soft, as the relief contours already do.

Walking away: right from everywhere on one wall. Keep every thread on one depth, since a thread
across a depth step breaks within a few centimetres.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
