---
id: looks-are-told-an-eased-dial-and-hour
title: A look is told a dial and an hour that never jump, so looks need not be dim to be safe
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/generator/mod.rs]
depends: []
added: 2026-12-22
---
Found by the second readings of the fifth crew's looks (2026-12-22, read not run). A look is a pure function of time, pulse, dial and hour: it cannot ease a step in what it is told. So a lamp that the dial or the hour switches is a cut, and the only way a reader could make such looks safe (never more than three rises of a tenth of full light in any second, D7) was to draw them dim: Who lives in the wardrobe (walls a twentieth to a tenth of full light), Under the wallpaper, the rollercoaster's cars, the sleeping door. They are safe and they are darker than their to-dos asked for.

Wanted: `GeneratorSource` hands a look a dial and an hour that move no faster than a set rate (the dial crosses its range in no less than about two seconds; a held or told hour slides to its new value over about two seconds of real time), so no look sees a jump whoever moves them (inspector, OSC, MIDI, cue, lab, phone). The look that sets a length of time with its dial (`dial_sets_its_length`) keeps its restart and settle wait. Then, look by look and each with its own recount, the dimmed looks may be brightened back toward what their to-dos asked: that is separate work, one to-do per look, never done without counting rises again.

Done when: a test in the generator tests drives `FrameSource::configure` with a dial jumping end to end on every frame for one second and shows the value the look is drawn with never moves faster than the set rate; the same for the hour; and every test that loops over the looks still passes. Dangerous kind (light on people): second reading and a real run before it lands. Who holds generator/mod.rs is the first crew: agree it with them first.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
