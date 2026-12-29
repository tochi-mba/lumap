# Notice

Required Notice: Copyright REX Technologies (https://github.com/tochi-mba/lumap)

lumap is free for personal and other non-commercial use under the PolyForm Noncommercial License
1.0.0, in [LICENSE.md](LICENSE.md). You may use it, change it and pass it on for any
non-commercial purpose, as long as this notice and the licence go with it. The licence itself is
what counts; this page only sums it up.

Making money with lumap needs a commercial licence from REX Technologies: selling it or
something built from it, paid shows and installations, or use in a business. Ask in an
[issue](https://github.com/tochi-mba/lumap/issues).

Versions up to 0.14.0 were released under MIT OR Apache-2.0. Whoever has one of those keeps it
under those terms.

## What lumap brings along

These parts are other people's work and keep their own licences:

- ffmpeg, as separate programs lumap runs (LGPL): pinned build
  `ffmpeg-n8.1.3-27-g8dca1586f4-win64-lgpl-shared-8.1` (tag `autobuild-2026-10-31-12-59`, source
  commit `https://github.com/FFmpeg/FFmpeg/commit/8dca1586f4`). Its licence is `ffmpeg\LICENSE.txt`
  and its origin and SHA-256 hashes are in `ffmpeg\VERSION.txt`. Owner confirmation of the
  `github.com/FFmpeg-Builds` organisation move and whether to attach the pinned source archive to
  lumap's own releases remain open.
- The hand-tracking models (Apache-2.0): [models/NOTICE.txt](models/NOTICE.txt) and
  [models/LICENSE-APACHE.txt](models/LICENSE-APACHE.txt).
- The Inter typeface (SIL Open Font License 1.1): [assets/fonts/LICENSE-Inter.txt](assets/fonts/LICENSE-Inter.txt).
- Spout2, built into lumap by `spout2-rs` (BSD-2-Clause).
- Python, as a separate program that runs the assistant (PSF License). Python's own licence text
  lies beside it as `python\LICENSE.txt`, and where it was downloaded from is in `python\VERSION.txt`.
- The Rust crates named in `Cargo.lock`, under the permissive licences listed in `deny.toml`:
  their copyright notices and licence texts are in
  [THIRD-PARTY-LICENCES.txt](THIRD-PARTY-LICENCES.txt).
