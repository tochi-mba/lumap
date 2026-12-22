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
Library audit 2026-12-22, read from the code, not run. A film's sound is dropped by -an (lumap-sources video/mod.rs 116), 4K is shrunk to 1080p (video/probe.rs 13), and a codec ffmpeg cannot read shows 'decoder ended without delivering a frame' (video/mod.rs 643); a film is not checked when dropped (dropped.rs 185). UI/UX: on drop, ffprobe is asked once and one line says what will happen: 'Plays without its sound - add it as a song?' (one click adds it to the soundtrack in step), 'Shown at 1080p', or 'lumap cannot play this kind of film. Convert it' (runs the bundled ffmpeg with progress and Cancel). Done: tests with a film with sound, a 4K film and a broken one; the words appear before the film is on the wall.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
