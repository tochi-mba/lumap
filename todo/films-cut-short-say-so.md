---
id: films-cut-short-say-so
title: A film that ends early says so, also when ffmpeg reports no fault
status: open
priority: 2
area: media
files: [crates/lumap-sources/src/video/mod.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `video/mod.rs` says "the film stopped in the middle" only when the decoder ended with a failure. A file that was cut off (a copy that stopped, a download that broke) can make ffmpeg end cleanly. `films-say-what-they-lost` is about importing only.

**What a person meets.** The film jumps back to its start or holds its last picture long before it should, and lumap says nothing.

**Done looks like.** An end that comes clearly before the length ffprobe gave (choose a margin that a normal file never reaches, and test it) counts as cut short, unless a trim or a cue ended it. A test makes a short film with ffmpeg, cuts the file, plays it through the real decoder and finds the sentence; whole films of several kinds stay silent.

**UI/UX.** The film's row in Design says "This film ends at 1:12 of 3:40: the file looks cut off. Copy it again." with an icon. In a live show the wall keeps the last picture or loops as set, and shows no words. The phone shows the same line where it shows other trouble. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/design/media.md`, `docs/reference/troubleshooting.md`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
