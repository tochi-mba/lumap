---
id: made-things-stay-safe
title: Made things stay safe and fast: flashes, white, eyes and frame time are limited by lumap, not by the maker
status: open
priority: 1
area: render
files: []
depends: [slow-looks-are-said-and-eased]
added: 2026-12-22
---
Owner 2026-12-22: 'we should have a way for users to make their own masks and room fx ... from the simple user to the most complex dev should be able to use it and customise as they want'. Part of one ladder (make-your-own-one-door): every made thing - look, room effect, face mask, game, Wall app - is made the same way, at whichever step suits the person, and a thing made at one step can be opened at the next. Anything a person, the Co-Pilot or a shader makes goes through the same last step before the projector, and so does everything else lumap draws (decided, D7: one limiter at the output, so built-in looks, layered films, games, lyric flashes and the strobe are held too): no more than three flashes a second (a limiter on how fast the whole picture's brightness may swing, the same one Tesla arcs needs: roomfx-tesla-arcs-stop-flickering), a cap on full white over large areas, the eye patches on any followed face, and a frame-time guard that halves the made thing's resolution, then its rate, with one line of words, rather than stuttering a show. A made thing that came from someone else (app-share-and-install) cannot read files, the network or the camera picture itself - only what lumap hands it. UI/UX: when a limit acts, the maker sees a small 'softened: too fast a flash' mark with 'Why?', so it is never a mystery; the owner can lift the white cap for a venue but not the eye patches; a strobe faster than three a second is only behind one owner switch that names the risk ('Faster flashing can trigger seizures in some people'), off in every new show, and a made or shared thing can never lift the limit. Done: a test with a 15-a-second strobe recipe measures at most three; a test with a slow shader sees the guard step down and say so; the limits are named in docs/make/safety.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22 (list audit C25, C27): proposed for the owner (D7): one limiter at the output, so built-in looks, layered films and the strobe are held to three flashes a second too, the strobe above that only behind an explicit owner switch that says what it risks. 'The fifteen built-ins' elsewhere means every room effect. The one exception to 'never raw code from an AI' is a shader when the owner ticked 'May write shaders' (companion-makes-things-when-asked).

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D7 is decided, no longer proposed: one limiter at the output holds everything to three flashes a second, built-in looks and the strobe included; faster strobe only behind an owner switch that names the risk; made and shared things can never lift it. This to-do owns the limiter; roomfx-tesla-arcs-stop-flickering, games-family-launcher-hands-and-flashing, show-lyric-and-word-hit-markers, make-with-a-shader-file and docs-rewrite-design-pages use it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C17: the frame-time guard here is the one step-down of slow-looks-are-said-and-eased (added to depends); this to-do adds only the word 'softened' for the safety limits.
