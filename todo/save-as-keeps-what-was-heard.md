---
id: save-as-keeps-what-was-heard
title: Save As into another folder loses the beats heard in songs named relative to the show
status: open
priority: 2
area: app
files: []
depends: []
added: 2026-12-22
---
Read from the code, not run: scan/home.rs bring_home rewrites soundtrack track paths that were relative to the old folder, but beatmap.songs is keyed by the same path (lumap-core beatmap.rs, SongBeat::path) and is not rewritten, so the songs have no beats until they are listened to again and a made show is called out of date (Beatmap::fingerprint hashes the path). Sounds in saved rooms (custom_atmospheres) and on the soundboard (soundboard_loops, custom:<path>) are not rewritten either. crates/lumap-session/src/pack.rs (Look::media_of) does all of these for a pack: share that walk. Done: a test that saves a show with a listened-to relative song into another folder and still finds its beat, and that the made show is not stale. UI/UX: none.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
