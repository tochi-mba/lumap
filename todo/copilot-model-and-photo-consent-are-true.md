---
id: copilot-model-and-photo-consent-are-true
title: Co-Pilot: the current Claude model, and no asking to send a photo that is never sent
status: open
priority: 1
area: assistant
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the Co-Pilot, the lab and MCP), read from the code, not run. assistant_anthropic.rs 24 has DEFAULT_MODEL = "claude-opus-5-5"; there is no picker, saved settings never migrate, and the fallback list (689) and the price table (assistant_prices.rs 41) miss claude-opus-5-6 and claude-sonnet-5-6 (current ids: claude-fable-5-2, claude-opus-5-6, claude-sonnet-5-6, claude-haiku-5-5); docs repeat the old one (co-pilot.md 10, cli.md 369, 394). Settings, the drawer and the phone ask to 'send a room photo to Claude' but no production code ever attaches one (assistant_bus.rs 852 'attachment: None,'), so the Co-Pilot cannot see the room and the consent is for nothing. docs lab.md 14 says camera images 'stay on the machine' while an AI agent on the lab uploads them; the lab can tick allow_camera_view itself (lab/act.rs 622); full Co-Pilot runs do not scrub local paths. UI/UX: a model picker in Settings with one line each on what it is good for and what it costs, 'Recommended' on the default; either the photo is really attached after a yes that shows the photo first, or every ask about it goes. Done: prices checked against the published ones, an old saved model moves to the new default once and says so, the lab cannot grant itself the camera, lab.md says what leaves the computer; tests.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, prove): The model half is written: default claude-opus-5-6, one move of the old default, 5.6 prices and fallbacks, costs say about. Where it stands: docs/plans/untested/copilot-model-and-photo-consent-are-true.md. Left: the model picker with a calmer place for the notice, Haiku 5.5 prices past 100,000 prompt tokens, the room photo consent, the lab's camera wording and self-granted camera view.

Note (2026-12-22, prove): From the reading of the lane's fixes, still to do: (a) the move is not said when the show file cannot be opened at start: run() in crates/lumap-app/src/editor/mod.rs loads the settings, which saves the move, then first_show ends the run before the notice shows, and the next start is quiet; (b) a model that is not in assistant_prices.rs is priced as Sonnet 4.6 without a word: say that the cost is a guess for a model lumap does not know; (c) no test covers the notice in lumap scans.
