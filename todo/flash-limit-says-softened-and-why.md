---
id: flash-limit-says-softened-and-why
title: The flash limit says when it acts, a faster strobe is the owner's switch, and nothing is painted past it
status: open
priority: 1
area: render
files: [crates/lumap-session/src/state/output_limit.rs, crates/lumap-core/src/flash_limit.rs, crates/lumap-app/src/editor/outputs.rs]
depends: []
added: 2026-12-22
---
Left from made-things-stay-safe. Done there: lumap-core flash_limit.rs is the one limiter, asked for every picture by Editor::output_scene (output_limit.rs); it holds each projector to three flashes a second and large white to about 80 %, and a tick in Settings lifts the white only. It sits per output, after Post::apply (contrast, gain, gamma), edge blend, beam dimming and tile, on the sum of all surfaces; its answer goes in as the master, which both renderers apply after those. Left: (1) A small mark 'Softened: too fast a flash' with 'Why?' at the thing that is on the wall; today it is one line in the status bar when it begins. White that is softened says nothing yet. (2) The owner's switch for a faster strobe (D7): off in every new show, naming the risk ('Faster flashing can trigger seizures in some people'), never saved in the show file and with no parameter address, so that no shared show, cue, phone, OSC or AI can lift it. It has to lift two things: the limiter, and GeneratorKind::safe_speed (project/flashing.rs), which draws the built-in strobe no faster than speed 1.2. (3) What outputs.rs paints over the scene is not seen by the limiter: the scan's patterns and the controller beacon (meant to be seen by a camera), the reveal after a scan, the hand ring and the corner handles. Measure the reveal and the hand ring; bring them in or show they cannot flash. (4) It counts light only. WCAG also counts flashes of saturated red, even where the light hardly changes: add red as a second count in flash_limit.rs. (5) A flash on less than 11 % of the picture (7 places of 64) is let through, and more when the rest is lit (a quarter of what is lit). On a large wall seen from near that can fill more of the eye than the guidance has in mind: decide by the size of the wall when a scan knows it. (6) A new limiter starts with each show opened, so three flashes may come just before a change of show and three just after. (7) docs/make/safety.md names every limit (docs/design/looks.md says them today). Done: a UI test clicks 'Why?'; a test that a show file and every parameter address leave the switch as it was; a red and green test picture is held.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
