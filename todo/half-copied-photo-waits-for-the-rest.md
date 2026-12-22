---
id: half-copied-photo-waits-for-the-rest
title: A JPEG that is still being copied is not shown half grey: lumap waits for the rest
status: open
priority: 2
area: sources
files: [crates/lumap-sources/src/sequence.rs, crates/lumap-sources/src/mend.rs]
depends: []
added: 2026-12-22
---
Split out of media-opens-in-its-true-colours on 2026-12-22; read from the code, nothing was run.

**What is true today.** A half-copied PNG is refused, and `mend.rs` opens it again when the rest has come (`a_half_copied_photo_is_opened_again_when_the_rest_of_it_has_arrived`). A JPEG is probably not: the `image` crate reads JPEG with its strict mode off, so a file cut short should decode with its lower part grey, with nothing in trouble and nothing looking at it again.

**Done looks like.** First a test that cuts a JPEG in half and shows the fault. Then a JPEG without its end mark (FF D9; other bytes may follow it) counts as not all there, so the existing mending waits and shows it when it is whole. Many good photos have bytes after the end mark (motion photos, depth): they still open. A photo that never gets its end is still shown once the file has not changed for a while, since half a photo is better than none: say in a comment how long and why.

**UI/UX.** In the places that say trouble today: "This photo is not all there yet. lumap will try again when the copy has finished." Nothing on the wall.

## Docs & ADRs to update

- `docs/design/media.md` (*Content that cannot be shown*), `docs/reference/troubleshooting.md`.
- `CHANGELOG.md` and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: none expected.
