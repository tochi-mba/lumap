---
id: start-again-is-never-a-flash
title: Start again pressed over and over never flashes the wall
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/generator/mod.rs]
depends: [looks-are-told-an-eased-dial-and-hour]
added: 2026-12-22
---
Found by the second readings of look-advent-door and look-rollercoaster (2026-12-22, read not run). A look with a beginning comes up from dark when it is started again. A look is told its own time, never its speed, so at speed 10 it comes up ten times as fast (the Advent door in 0.15 s): Start again pressed three or more times a second (a held key, a MIDI pad, OSC, a cue list that loops) makes three or more rises of a tenth of full light in a second (D7). Only the output limiter would catch it, and the limiter is a backstop, never the reason a look is safe.

Wanted: one guard in `GeneratorSource` for every look that has a beginning: a Start again is taken at most once a second of real time (the last one asked for is always taken in the end), whoever asks. No look carries its own.

Done when: a generator test presses Start again twenty times in one second at speed 10 on every look whose `has_beginning` is true and counts at most three rises of a tenth in any place in any second. Dangerous kind (light on people): second reading and a real run before it lands. The first crew holds generator/mod.rs: agree it with them.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
