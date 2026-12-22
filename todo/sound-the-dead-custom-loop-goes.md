---
id: sound-the-dead-custom-loop-goes
title: The pointer's old *Custom loop* sound leaves the show file too, and an old show still opens
status: open
priority: 3
area: ambient
files: [crates/lumap-core/src/spatial_grab_audio.rs, crates/lumap-core/src/game/spatial_audio.rs, crates/lumap-sources/src/audio/spatial_sfx.rs, docs/ordinary-names.txt]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22. The first part is written: the list under *Gyro pointer audio* no longer offers the style, the field *Custom loop file* and `set_custom_loop` are gone, and a show that has the style says *Plain tone* and sounds as it did.

**What is left.** The style and its path are still stored: `GyroAudioStyle::CustomLoop` (`custom_loop`) and `GyroAudioConfig::custom_loop_path`, in the show file (`followers.grab.gyro_audio`) and in the room file (`ambient-room.toml`, `RoomAmbient::followers`). This part changes a file format, so it is built, tested and reviewed, never written first.

**The trap.** Do not just delete the variant. A show with `style = "custom_loop"` would then not open, and a room file with it would be read as damaged: set aside, and the room lost. The room file does not go through `project::migrate`, so a migration of the show alone is not enough. Reading the old name as another style (a serde alias) covers both.

**Done looks like.** The variant, its tone and the path field are gone. A show and a room file with the old style both open with no error and no warning, and play the style lumap starts with (*Off*); a literal old show and a literal old room file are read by tests. The path must not make lumap say that the show was made with a newer lumap (`state/newer_file.rs` compares what saving would drop). The arm `custom_loop` of `PointerAudioParams::from_config` goes too.

**Also.** The line `Custom loop file` in `docs/ordinary-names.txt` names a field that is gone, and `cargo xtask check-site-docs` fails until it is deleted (another crew held that file).

**UI/UX.** An old show's pointer sound reads *Off* and is silent, where it now reads *Plain tone*. Nothing else moves.

**Owner decision.** none of D1 to D14 binds it. The lead decided on 2026-12-22 that the control goes.

## Docs & ADRs to update

- `docs/ordinary-names.txt`; the card spatial-audio-clocks-soundboard-and-gyro.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`).
- ADR: none expected; a schema bump only if a migration is used (CLAUDE.md, Conventions).

Note (2026-12-22, worktree-agent-ad25fd73620cac14d): Written 2026-12-22, not built or run: see docs/plans/untested/sound-the-dead-custom-loop-goes.md
