---
id: beat-model-for-songs
title: A learned beat model beside lumap's own ears
status: open
priority: 3
area: music
files: [crates/lumap-sources/src/audio/listen.rs, installer/fetch-models.ps1]
depends: []
added: 2026-12-20
---
Step two of better-ears-for-songs (step one keeps every heard beat, the metre and how sure lumap was). Run the small Beat This! model through tract-onnx, fetched and pinned by installer/fetch-models.ps1 with a models/NOTICE.txt entry. Compute its spectrum in Rust at 22 050 Hz (1024 window, hop 441, 128 bands) and move LISTEN_RATE there (production listens at 11 025 today) once both ears are tested at it. Run it on the show maker's thread in 30-second pieces, filling SongBeat beats, per_bar and sure; fall back to listen_detail when the model is missing or its sure is lower. The ignored test listen_to_a_song prints both answers side by side. Needs first: a conversion of the small checkpoint, proof that tract runs every part of it, its time on the laptop, and the owner's view on the training-data note. Also wanted on the song strip: 'Not sure of the one: check bar 1' when sure is under 0.45.

## Docs & ADRs to update

- docs/perform/show-maker.md, docs/adr/0008-better-ears-for-songs.md, models/NOTICE.txt, CHANGELOG.md.
