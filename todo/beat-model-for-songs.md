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

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `LISTEN_RATE` (11 025) is in
`crates/lumap-sources/src/audio/mod.rs`; `listen_detail` is in
`crates/lumap-sources/src/audio/listen.rs` (about line 826); `SongBeat` is in
`crates/lumap-core/src/beatmap.rs`; the show maker's thread is
`crates/lumap-sources/src/showmaker.rs`; `tract-onnx` is already pinned in `Cargo.toml`
(=0.23.9); the models' pins and SHA-256 are in `installer/fetch-models.ps1` and their
notices in `models/NOTICE.txt`; the decision so far is `docs/adr/0008-better-ears-for-
songs.md`; the song strip is `crates/lumap-app/src/editor/panels/steps/beat_strip.rs` and
`beat_strip/`.

Not ready to build. Four things come first and each can stop it; do them as a short study
and write the answers into ADR 0008:
1. a conversion of the small checkpoint to ONNX that tract loads;
2. proof that tract runs every operator in it (a test that loads it and runs one piece);
3. its time on the owner's laptop for a four-minute song, and that a show playing at the
   same time drops no frames;
4. the owner's view on the training-data note and the model's licence. This one is his to
   decide.

Done looks like (after the study):
- A test with the model present: a made song with a known beat gives `beats`, `per_bar`
  and `sure`; with the model file missing, the same call gives today's answer and no
  error.
- The ignored `listen_to_a_song` prints both ears side by side.
- Both ears pass their tests at 22 050 Hz before `LISTEN_RATE` moves.
- The installer smoke test finds the model and its notice.

UI/UX:
- A person sees better bars, not a new control. No switch for "which ear" in the plain
  view; an expert can pick it in the song's fold ("Beat finder: lumap's own / learned")
  only if the study shows cases where each wins.
- While a long song is read, the song strip shows progress in words ("Listening: 1:30 of
  4:10") and the show can be made from what is heard so far.
- "Not sure of the one: check bar 1" is engineer's shorthand. Say: "lumap is not sure
  where the bars start in this song. Play it and press *The bar starts here* on a
  downbeat." with that button on the strip (check the name the strip uses today for moving
  the bar and use that).
- The model missing or unreadable: nothing is said to a beginner (lumap's own ears work);
  the log has one line.
- In a show: listening never starts by itself while live.
- Docs: `docs/perform/show-maker.md`, `docs/perform/music.md`; CHANGELOG.

Split when taken: 1. the study above, ending in the ADR and the owner's yes or no;
2. the spectrum at 22 050 Hz and both ears tested at it; 3. the model run on the show
maker's thread with the fallback; 4. the words on the song strip.

## Docs & ADRs to update

- docs/perform/show-maker.md, docs/adr/0008-better-ears-for-songs.md, models/NOTICE.txt, CHANGELOG.md.
