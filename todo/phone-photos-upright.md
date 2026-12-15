---
id: phone-photos-upright
title: A photo from a phone comes in the right way up
status: open
priority: 2
area: media
files: [crates/lumap-sources/src/lib.rs]
depends: []
added: 2026-12-15
---
Fault, seen in the code: Frame::load in crates/lumap-sources/src/lib.rs opens a picture with the
image crate and never reads the rotation a phone writes into it (the EXIF orientation), and
nothing else in the crates does. A photo taken upright on a phone therefore lies on its side on
the wall.

Do: read the orientation when a picture is opened (the image crate's decoder can give it, if the
pinned version has ImageDecoder::orientation and DynamicImage::apply_orientation) and turn the
pixels, for pictures, photo frames and frame folders alike. The thumbnail must match.

Done when: a test loads one small JPEG for each of the eight orientations, made by the test
itself, and gets the same picture from all eight.
