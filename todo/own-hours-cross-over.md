---
id: own-hours-cross-over
title: A piece with hours of its own fades like a part of the day
status: open
priority: 3
area: ambient
files: [crates/lumap-core/src/project/ambient_ops.rs, crates/lumap-app/src/editor/panels/steps/ambient/day_strip.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 (read from the code, not run). `Project::day_part_crossing` only looks at the edges of the eight parts of the day. A piece whose edge was dragged on the Day strip, or whose hours were written in the show file (6.5 to 9.0), starts or ends at another moment, and there it still cuts in a dark room.

Wanted: every edge of a drawn piece's hours crosses over the same minutes. Mind two edges closer together than the crossfade (19:57 and 20:00): the function takes one set of pieces from before the whole ramp, so a piece that has already ended would come back part way in. A share worked out for each piece from its own next edge avoids that. The same happens with *Follow real sun* on a short winter day: its parts can be 45 minutes long, and *Day-part crossfade* goes up to 60, so the piece of the part before comes back and the piece of a part shorter than the crossfade is not drawn in its own time.

Done when: a test with hours 18.0 to 19.5 and 19.5 to 23.0 finds both pieces part way in just before 19:30 and never more light than one of them at full, a second test with edges three minutes apart never brings a finished piece back, and `docs/ambient/day-parts.md` no longer says such a piece comes and goes at once.

## Docs & ADRs to update

- User documentation pages: `docs/ambient/day-parts.md`, if what a person sees changes.
- UI copy, glossary & validation: `docs/terms.json` only for a new word.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: `CHANGELOG.md`.
