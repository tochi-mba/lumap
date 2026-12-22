---
id: films-say-what-they-lost
title: Films: sound, 4K and a codec lumap cannot read are said when the film is dropped
status: open
priority: 2
area: media
files: []
depends: []
added: 2026-12-22
---
Library audit 2026-12-22. The first part is written (docs/plans/untested/films-say-what-they-lost.md): a film that is
dropped, picked or pasted is looked at first, a card says what it loses, one press puts its sound in the music, and a film
ffmpeg gets no picture from is left out with the reason.

Left:
- Convert it: a film lumap cannot play offers to run the bundled ffmpeg, with progress and Cancel. It runs a program and
  writes a file, so it is built, tested and reviewed, never written first. ffmpeg cannot convert a film it has no decoder
  for (the case tested), so find out first which films a conversion would help.
- In step: the sound joins the end of the show's music and plays with the music, not with the film. Playing it in step with
  its film needs a design (a film loops, starts with its cue and can be paused; a song does none of that).
- Relink file..., and Add frame folder..., do not look at the film first (frame_actions.rs).
- A film already in a show that will not play still says 'decoder ended without delivering a frame' (video/mod.rs).

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a668c42d5e11aa589): Written 2026-12-22, not built or run: see docs/plans/untested/films-say-what-they-lost.md
