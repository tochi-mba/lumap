---
id: long-films
title: Hours of film without surprises: space known beforehand, no second copy, music safe from a crash
status: open
priority: 2
area: record
files: [crates/lumap-sources/src/record/sound.rs, crates/lumap-sources/src/recorder/writer.rs, crates/lumap-sources/src/recorder/files.rs, crates/lumap-app/src/editor/record/app.rs, crates/lumap-app/src/editor/panels/steps/record.rs]
depends: []
added: 2026-12-15
---
What is wrong: **A long film needs its own size again in free space, twice.** Seen in the code:
`files.rs:192-209` copies it to tidy it, `record/sound.rs` copies it again for the music. The
limits (500 MB, 2 GB, `files.rs:18-20`) do not count that. An hour is about 3.6 GB. When the copy
fails, the film stays silent.

What is wrong: **What was heard is only in memory.** Seen in the code: after a crash or power cut
the film survives, its music is lost for good. A large leftover is also tidied before the *next*
film starts (`writer.rs:443`), so that film's first minutes are missed.

The plan: Long films.

**What:** hours without surprises: space known beforehand, no second and third copy, music safe
from a crash.
**Why you would notice:** "About 9 hours fit" on the card, and a film ready seconds after you
stop.
**How:** write with ffmpeg's `hybrid_fragmented`, so finishing writes an index in place instead of
copying (check that the pinned 8.1 build lists it; else keep the copy). Keep a small journal
beside the film of what was heard and each camera's delay. The music step still makes one copy, so
count it: warn when free space is under film so far plus 500 MB. Tidy leftovers at start-up in the
background, never before a new film. After 2 hours begin a new part, shown as one take.
**Files:** `record/mod.rs:208-246`, `recorder/files.rs`, `writer.rs:443`, `record/sound.rs`,
`record/app.rs`, `record.rs`.
**Needs:** nothing.
**Risk and fallback:** a film cut off by a crash still needs tidying once: the journal says it was
not finished.
**Done when:** a test kills the writer and gets the film *with* its music next start; a 3-hour
fake film finishes without a second video copy.
**Size:** medium. **Value** 3. **Sure** 4.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** crates/lumap-sources/src/record/mod.rs (the ffmpeg arguments: `-movflags` at line 209; the test in record/tests.rs asks for `frag_keyframe`), record/sound.rs (the music copy, `-movflags` at lines 279 and 348), crates/lumap-sources/src/recorder/files.rs and writer.rs, crates/lumap-app/src/editor/record/app.rs, and the Recording card in crates/lumap-app/src/editor/panels/steps/record.rs (it already says "The disk is filling up: {} left. The recording stops before it is full." and "Finishing the recording"). `hybrid_fragmented` was not found by grep.

**UI/UX:**
- Where: Perform workspace, the Recording card.
- Before recording, one line: "About 9 hours fit on this disk." Under one hour: "Only about 40 minutes fit. Free some space or pick another folder." with **Open recordings folder** (it exists).
- While recording: the same line counts down, in words and numbers, not a bar's colour alone.
- Stopping: "Finishing the recording" for seconds, not minutes. If the music still has to be put in: "Adding the sound: about 1 minute", and the film can already be opened without sound if the person cannot wait.
- Not enough room for the music copy: "Not enough room to add the sound. The film is saved without it; free <size> and press **Add the sound**." The film is never lost for the sound's sake.
- After a crash or a power cut: at the next start a notice, "lumap was closed while recording. The film is saved, with its sound." or "... The sound could not be saved." with **Show it**. Tidying it runs in the background and never holds up a new recording.
- A film over two hours is shown as one take in the list, though it is several files; the folder shows the parts with names that sort in order.
- Live show: none of this draws on the wall or holds a frame; a full disk stops the recording, never the show.
- Phone remote: the show tab's recording state uses the same words.

**Done looks like, besides the two tests above:** a test with a fake free-space reading reads the "fit" line on the card (UI test by its words) for plenty, little and none; a test kills the writer mid-film and the next start finds the film and its sound from the journal; a three-hour fake film (the `FakeEncoders`) finishes with no second video copy, counted by the files written; the pinned ffmpeg build is asked whether it knows `hybrid_fragmented` and the answer is in the pull request (if not, the copy stays and only the rest is done); the recording guide; CHANGELOG.md. A reviewer who did not write it (it writes and deletes a person's files).

**Split when taken:** 1. The journal of what was heard, and sound after a crash. 2. "About 9 hours fit" and the warnings, counting the music copy. 3. No second copy (`hybrid_fragmented`), if the pinned ffmpeg has it. 4. Tidying in the background; parts after two hours.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-long-films.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: raised to priority 2 (audit section 3, priority inversion): a to-do of that priority has this one in its depends.
