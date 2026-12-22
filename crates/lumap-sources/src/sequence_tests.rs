//! Tests of [`super`]: clips, GIFs, folders, photos and the pictures too big to open.

use super::*;

fn frame(v: u8) -> Arc<Frame> {
    Arc::new(Frame::solid(2, 2, [v, v, v, 255]))
}

/// Minimal JPEG with an EXIF APP1 orientation tag (`1..=8`) around a `4 x 2` asymmetric
/// pixel pattern (top-left `[255, 0, 0]`, bottom-right `[0, 0, 255]`).
fn jpeg_with_orientation(orientation: u16) -> Vec<u8> {
    let mut img = image::RgbImage::from_pixel(4, 2, image::Rgb([10, 200, 10]));
    img.put_pixel(0, 0, image::Rgb([255, 0, 0]));
    img.put_pixel(3, 1, image::Rgb([0, 0, 255]));
    let mut buf = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new(&mut buf);
    enc.encode_image(&image::DynamicImage::ImageRgb8(img))
        .unwrap();
    // Build EXIF APP1 segment (little-endian TIFF header + 1 IFD0 entry: tag 0x0112 Orientation).
    let mut exif = Vec::new();
    exif.extend_from_slice(b"Exif\0\0");
    exif.extend_from_slice(b"II"); // little-endian
    exif.extend_from_slice(&42u16.to_le_bytes());
    exif.extend_from_slice(&8u32.to_le_bytes()); // IFD0 offset
    exif.extend_from_slice(&1u16.to_le_bytes()); // 1 entry
    exif.extend_from_slice(&0x0112u16.to_le_bytes()); // Orientation tag
    exif.extend_from_slice(&3u16.to_le_bytes()); // SHORT
    exif.extend_from_slice(&1u32.to_le_bytes()); // count
    exif.extend_from_slice(&orientation.to_le_bytes());
    exif.extend_from_slice(&0u16.to_le_bytes()); // padding
    exif.extend_from_slice(&0u32.to_le_bytes()); // next IFD
    let seg_len = (exif.len() + 2) as u16;
    let mut out = Vec::with_capacity(buf.len() + exif.len() + 4);
    out.extend_from_slice(&buf[..2]); // SOI 0xFF 0xD8
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&seg_len.to_be_bytes());
    out.extend_from_slice(&exif);
    out.extend_from_slice(&buf[2..]);
    out
}

#[test]
fn clip_timing() {
    let c = Clip::constant_rate(vec![frame(0), frame(1), frame(2)], 10.0);
    assert_eq!(c.duration, 0.3);
    assert_eq!(c.index_at(0.0), Some(0));
    assert_eq!(c.index_at(0.15), Some(1));
    assert_eq!(c.index_at(0.29), Some(2));
    assert_eq!(c.index_at(5.0), Some(2));
    assert_eq!(
        Clip::constant_rate(vec![frame(0)], 0.0).duration,
        1.0 / 25.0,
        "bad fps falls back"
    );
    assert_eq!(Clip::constant_rate(vec![], 10.0).index_at(0.0), None);
    let d = Clip::with_delays(vec![frame(0), frame(1)], &[0.5]);
    assert_eq!(d.starts, [0.0, 0.5]);
    assert!(
        (d.duration - 0.6).abs() < 1e-9,
        "missing delays default to 0.1 s"
    );
    assert_eq!(d.index_at(0.49), Some(0));
    assert_eq!(d.index_at(0.5), Some(1));
}

/// CRC-32 as PNG chunks use it, to give a picture's header a size it does not have.
fn png_crc(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[test]
fn a_picture_too_big_to_open_is_refused_from_its_header_with_a_sentence() {
    let dir = tempfile::tempdir().unwrap();
    // A small PNG whose header says 20000 by 20000 pixels (1.6 GB once decoded).
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([9, 9, 9, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    png[16..20].copy_from_slice(&20_000u32.to_be_bytes());
    png[20..24].copy_from_slice(&20_000u32.to_be_bytes());
    let crc = png_crc(&png[12..29]);
    png[29..33].copy_from_slice(&crc.to_be_bytes());
    let huge = dir.path().join("huge.png");
    std::fs::write(&huge, &png).unwrap();
    let why = Frame::load(&huge).unwrap_err().to_string();
    assert!(
        why.contains("20000 by 20000 pixels, too big to open"),
        "{why}"
    );
    // The same file as a frame of a sequence is refused the same way.
    let seq = dir.path().join("seq");
    std::fs::create_dir(&seq).unwrap();
    std::fs::write(seq.join("frame_000.png"), &png).unwrap();
    let why = SequenceSource::open(&seq, 10.0, Playback::default())
        .err()
        .unwrap()
        .to_string();
    assert!(why.contains("too big to open"), "{why}");
    // A GIF whose screen is 20000 by 20000 is refused before a frame is decoded.
    let gif = dir.path().join("huge.gif");
    {
        let file = std::fs::File::create(&gif).unwrap();
        let mut enc = image::codecs::gif::GifEncoder::new(file);
        let img = image::RgbaImage::from_pixel(3, 3, image::Rgba([1, 2, 3, 255]));
        enc.encode_frame(image::Frame::new(img)).unwrap();
    }
    let mut bytes = std::fs::read(&gif).unwrap();
    bytes[6..8].copy_from_slice(&20_000u16.to_le_bytes());
    bytes[8..10].copy_from_slice(&20_000u16.to_le_bytes());
    std::fs::write(&gif, &bytes).unwrap();
    let why = SequenceSource::open(&gif, 25.0, Playback::default())
        .err()
        .unwrap()
        .to_string();
    assert!(why.contains("too big to open"), "{why}");
    // Up to the limit a picture may open; past it, never.
    assert!(too_many_pixels(10_000, 10_000).is_none());
    assert!(too_many_pixels(10_000, 10_001).is_some());
    assert!(too_many_pixels(u32::MAX, u32::MAX).is_some());
}

#[test]
fn a_long_gif_keeps_only_the_frames_that_fit_in_memory() {
    let mut gif = Vec::new();
    {
        let mut enc = image::codecs::gif::GifEncoder::new(&mut gif);
        for v in 0..6u8 {
            let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([v, v, v, 255]));
            enc.encode_frame(image::Frame::new(img)).unwrap();
        }
    }
    // Frames of 64 bytes against a budget of 200: four are kept (the fourth crosses it),
    // and the fifth and sixth are never decoded.
    let mut seen = 0usize;
    let clip = Clip::read_gif_within(std::io::Cursor::new(&gif), MAX_FRAMES, 200, |f| {
        seen += 1;
        f
    })
    .unwrap();
    assert_eq!(clip.frames.len(), 4);
    assert_eq!(seen, 4);
    // Within the real budget every frame stays.
    let all = Clip::read_gif(std::io::Cursor::new(&gif), MAX_FRAMES, fit_width).unwrap();
    assert_eq!(all.frames.len(), 6);
}

#[test]
fn folder_and_gif_sources() {
    let dir = tempfile::tempdir().unwrap();
    let seq = dir.path().join("seq");
    std::fs::create_dir(&seq).unwrap();
    for i in 0..3 {
        image::RgbaImage::from_pixel(4, 2, image::Rgba([i * 50, 0, 0, 255]))
            .save(seq.join(format!("frame_{i:03}.png")))
            .unwrap();
    }
    std::fs::write(seq.join("notes.txt"), "ignored").unwrap();
    let mut s = SequenceSource::open(&seq, 10.0, Playback::default()).unwrap();
    assert!(s.is_live());
    assert_eq!(s.frame(0.0).unwrap().pixel(0, 0)[0], 0);
    assert_eq!(s.frame(0.15).unwrap().pixel(0, 0)[0], 50);
    assert_eq!(s.frame(0.35).unwrap().pixel(0, 0)[0], 0, "looped");
    let mut once = Playback::default();
    once.looping = false;
    s.set_playback(&once);
    assert_eq!(
        s.frame(5.0).unwrap().pixel(0, 0)[0],
        100,
        "holds the last frame"
    );
    once.restart_token = 1;
    s.set_playback(&once);
    assert_eq!(s.position(), 0.0);

    // GIF with two frames.
    let gif = dir.path().join("anim.gif");
    {
        let file = std::fs::File::create(&gif).unwrap();
        let mut enc = image::codecs::gif::GifEncoder::new(file);
        enc.set_repeat(image::codecs::gif::Repeat::Infinite)
            .unwrap();
        for v in [10u8, 200u8] {
            let img = image::RgbaImage::from_pixel(3, 3, image::Rgba([v, v, v, 255]));
            let f = image::Frame::from_parts(img, 0, 0, image::Delay::from_numer_denom_ms(200, 1));
            enc.encode_frame(f).unwrap();
        }
    }
    let mut g = SequenceSource::open(&gif, 25.0, Playback::default()).unwrap();
    assert_eq!(g.frame(0.0).unwrap().pixel(0, 0)[0], 10);
    assert_eq!(g.frame(0.25).unwrap().pixel(0, 0)[0], 200);

    let empty = dir.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    assert!(SequenceSource::open(&empty, 25.0, Playback::default()).is_err());
    assert!(SequenceSource::open(&dir.path().join("missing"), 25.0, Playback::default()).is_err());
    std::fs::write(dir.path().join("bad.gif"), b"GIF89a junk").unwrap();
    assert!(SequenceSource::open(&dir.path().join("bad.gif"), 25.0, Playback::default()).is_err());
    let single = SequenceSource::new(
        Clip::constant_rate(vec![frame(1)], 1.0),
        Playback::default(),
    );
    assert!(!single.is_live());
}

/// `names` as a folder's files are put in order, from the wrong end first.
fn in_order<'a>(names: &[&'a str]) -> Vec<&'a str> {
    let mut sorted: Vec<&str> = names.iter().rev().copied().collect();
    sorted.sort_by(|a, b| numbered_order(Path::new(a), Path::new(b)));
    sorted
}

#[test]
fn numbers_in_file_names_are_put_in_order_as_numbers() {
    let folders: [&[&str]; 10] = [
        &["1.png", "2.png", "10.png", "11.png"],
        &["frame_9.png", "frame_10.png", "frame_100.png"],
        // Leading zeros, all alike or only some.
        &["f_008.png", "f_009.png", "f_010.png"],
        &["f_01.png", "f_2.png", "f_03.png", "f_10.png"],
        // Two numbers in a name: the first decides, then the second.
        &["shot2_9.png", "shot2_10.png", "shot10_1.png"],
        // No number at all, and one name that is the start of another.
        &["door.png", "wall.png", "window.png"],
        &["frame.png", "frame1.png", "frame2.png"],
        // Capitals come first and the extension last, as in the plain order.
        &["B2.png", "B10.png", "a1.png"],
        &["1.JPG", "1.jpg", "1.png", "2.JPG"],
        // Longer than any number type holds.
        &[
            "99999999999999999999999999999999999999999.png",
            "100000000000000000000000000000000000000000.png",
        ],
    ];
    for expected in folders {
        assert_eq!(in_order(expected), expected);
    }
}

/// Every name against every other, both ways round: a sort may panic on an order that
/// contradicts itself, and only a name and itself may count as the same.
#[test]
fn any_two_file_names_have_one_order() {
    let names = [
        "",
        "0.png",
        "00.png",
        "1",
        "001.png",
        "01.png",
        "1.png",
        "1a.png",
        "2 (1).png",
        "2.png",
        "10.png",
        // The biggest `u128`, one more, and far more.
        "340282366920938463463374607431768211455.png",
        "340282366920938463463374607431768211456.png",
        "1000000000000000000000000000000000000000000.png",
        "B2.png",
        "B10.png",
        "a.png",
        "a1.png",
        "a01b1.png",
        "a1b01.png",
        "a1b1.png",
        "a01b2.png",
        "a1b2.png",
        "ab.png",
        "é2.png",
        "é10.png",
    ];
    for (i, a) in names.iter().enumerate() {
        for (j, b) in names.iter().enumerate() {
            let order = numbered_order(Path::new(a), Path::new(b));
            assert_eq!(order, i.cmp(&j), "{a:?} against {b:?}");
        }
    }
}

#[test]
fn names_that_differ_only_in_leading_zeros_always_come_the_same_way_round() {
    let expected = ["001.png", "01.png", "1.png", "2.png"];
    assert_eq!(in_order(&expected), expected);
    assert_eq!(in_order(&["1.png", "2.png", "001.png", "01.png"]), expected);
}

#[test]
fn a_folder_of_frames_numbered_without_zeros_plays_in_number_order() {
    let dir = tempfile::tempdir().unwrap();
    let numbers = [1u8, 2, 10, 11];
    for n in numbers {
        image::RgbaImage::from_pixel(2, 2, image::Rgba([n * 20, 0, 0, 255]))
            .save(dir.path().join(format!("{n}.png")))
            .unwrap();
    }
    let mut s = SequenceSource::open(dir.path(), 10.0, Playback::default()).unwrap();
    let played = [0.0, 0.15, 0.25, 0.35].map(|t| s.frame(t).unwrap().pixel(0, 0)[0] / 20);
    assert_eq!(played, numbers);
}

#[test]
fn oversized_frames_are_scaled_down() {
    let big = Frame::from_fn(4000, 1000, |x, _| [(x % 256) as u8, 0, 0, 255]);
    let small = fit_width(big);
    assert_eq!((small.width, small.height), (1920, 480));
    assert_eq!(fit_width(Frame::solid(10, 10, [0; 4])).width, 10);
}

#[test]
fn parallel_folder_load_preserves_frame_order_and_errors() {
    let dir = tempfile::tempdir().unwrap();
    let seq = dir.path().join("many");
    std::fs::create_dir(&seq).unwrap();
    for i in 0..8u8 {
        image::RgbaImage::from_pixel(2, 2, image::Rgba([i * 20, i, 0, 255]))
            .save(seq.join(format!("frame_{i:03}.png")))
            .unwrap();
    }
    let mut s = SequenceSource::open(&seq, 10.0, Playback::default()).unwrap();
    for i in 0..8u8 {
        let f = s.frame(f64::from(i) * 0.1 + 0.01).unwrap();
        assert_eq!(f.pixel(0, 0), [i * 20, i, 0, 255]);
    }
    // Corrupt file in the middle reports error cleanly.
    std::fs::write(seq.join("frame_005.png"), b"not a png").unwrap();
    assert!(SequenceSource::open(&seq, 10.0, Playback::default()).is_err());
}

#[test]
fn folder_sequence_applies_all_eight_exif_orientations() {
    let dir = tempfile::tempdir().unwrap();
    for orientation in 1u16..=8 {
        let p = dir.path().join(format!("o{orientation}.jpg"));
        std::fs::write(&p, jpeg_with_orientation(orientation)).unwrap();
        let f = load_oriented_frame(&p).unwrap();
        let expected_size = if orientation >= 5 { (2, 4) } else { (4, 2) };
        assert_eq!(
            (f.width, f.height),
            expected_size,
            "EXIF orientation {orientation} dimensions"
        );
    }
    // Orientation 6 (Rotate 90 CW) turns 4x2 (red at (0,0)) into 2x4 (red at top-right (1,0)).
    let p6 = dir.path().join("o6.jpg");
    let f6 = load_oriented_frame(&p6).unwrap();
    assert!(f6.pixel(1, 0)[0] > 180 && f6.pixel(0, 0)[1] > 120);
}

#[test]
fn a_photo_is_upright_and_its_longest_side_is_shrunk_to_4096() {
    let dir = tempfile::tempdir().unwrap();
    // A phone photo taken upright (EXIF direction 6) stands upright, as its thumbnail does.
    let p6 = dir.path().join("o6.jpg");
    std::fs::write(&p6, jpeg_with_orientation(6)).unwrap();
    let f6 = load_photo(&p6).unwrap();
    assert_eq!((f6.width, f6.height), (2, 4));
    assert!(f6.pixel(1, 0)[0] > 180 && f6.pixel(0, 0)[1] > 120);
    // Small enough photos keep their size; sequences still stop at 1920 wide.
    assert_eq!(photo_size(4096, 3000), None);
    assert_eq!(photo_size(100, 100), None);
    // Over 4096 on the long side, upright or flat, the long side becomes 4096.
    assert_eq!(photo_size(8000, 6000), Some((4096, 3072)));
    assert_eq!(photo_size(6000, 8000), Some((3072, 4096)));
    assert_eq!(photo_size(9000, 1), Some((4096, 1)));
    // A tall photo, from a file: its height was never limited before.
    let tall = dir.path().join("tall.png");
    image::RgbaImage::from_fn(60, 5000, |_, y| {
        image::Rgba([if y < 2500 { 255 } else { 0 }, 0, 0, 255])
    })
    .save(&tall)
    .unwrap();
    let f = load_photo(&tall).unwrap();
    assert_eq!((f.width, f.height), (49, 4096));
    assert!(f.pixel(24, 100)[0] > 250 && f.pixel(24, 4000)[0] < 5);
    // The same file as a frame of a sequence keeps the sequence's rule (width only).
    let seq = load_oriented_frame(&tall).unwrap();
    assert_eq!((seq.width, seq.height), (60, 5000));
}

#[test]
fn folder_sequence_keeps_budget_ahead_of_playhead_without_2000_cap() {
    let dir = tempfile::tempdir().unwrap();
    let seq = dir.path().join("streamed");
    std::fs::create_dir(&seq).unwrap();
    // Each 8x8 frame is 256 bytes; a 768-byte budget holds 3 frames ahead of the playhead.
    for i in 0..10u8 {
        image::RgbaImage::from_pixel(8, 8, image::Rgba([i * 25, 0, 0, 255]))
            .save(seq.join(format!("f_{i:03}.png")))
            .unwrap();
    }
    let mut s = SequenceSource::open_with_budget(&seq, 10.0, Playback::default(), 768).unwrap();
    if let Backing::Folder(ref f) = s.backing {
        assert!(
            f.cache_bytes <= 768,
            "initial cache {} <= 768",
            f.cache_bytes
        );
    }
    for i in 0..10u8 {
        let f = s.frame(f64::from(i) * 0.1 + 0.01).unwrap();
        assert_eq!(f.pixel(0, 0)[0], i * 25);
    }
    if let Backing::Folder(ref f) = s.backing {
        assert!(
            f.cache_bytes <= 768 + 256,
            "streaming cache {} stays bounded near budget",
            f.cache_bytes
        );
    }
}

/// A small grey PNG whose header says it is `w` by `h` pixels (its data is for 2 by 2).
fn grey_png_claiming(w: u32, h: u32) -> Vec<u8> {
    let mut png = Vec::new();
    image::GrayImage::from_pixel(2, 2, image::Luma([9]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    png[16..20].copy_from_slice(&w.to_be_bytes());
    png[20..24].copy_from_slice(&h.to_be_bytes());
    let crc = png_crc(&png[12..29]);
    png[29..33].copy_from_slice(&crc.to_be_bytes());
    png
}

#[test]
fn the_108_and_200_megapixel_photos_of_todays_phones_still_open_but_not_as_sequence_frames() {
    let dir = tempfile::tempdir().unwrap();
    for (w, h) in [(12_000, 9_000), (16_320, 12_240)] {
        let path = dir.path().join(format!("phone_{w}.png"));
        std::fs::write(&path, grey_png_claiming(w, h)).unwrap();
        // The header passes; only this file's cut-short data fails to decode.
        let why = Frame::load(&path).unwrap_err().to_string();
        assert!(
            !why.contains("too big"),
            "a {w} by {h} photo is let in: {why}"
        );
        assert!(!why.contains("more memory"), "and given the memory: {why}");
        assert!(photo_too_big(w, h).is_none());
        // As one frame of many it is still refused.
        let why = load_oriented_frame(&path).unwrap_err().to_string();
        assert!(why.contains("too big to open"), "{why}");
    }
    assert!(
        photo_too_big(16_000, 16_000).is_none(),
        "256 megapixels opens"
    );
    assert!(photo_too_big(16_000, 16_001).is_some());
}

#[test]
fn a_photo_far_bigger_than_shown_is_averaged_straight_down_to_size() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("panorama.png");
    image::GrayImage::from_fn(9_000, 10, |x, _| {
        image::Luma([if x % 2 == 0 { 0 } else { 200 }])
    })
    .save(&path)
    .unwrap();
    let f = Frame::load(&path).unwrap();
    assert_eq!((f.width, f.height), (PHOTO_LONG_SIDE, 5));
    // Averaged, not sampled: the stripes come out as an even grey, not black or white.
    let mid = &f.rgba[(2 * f.width as usize + 2000) * 4..][..4];
    assert!((50..=150).contains(&mid[0]), "{mid:?}");
    assert_eq!(mid[3], 255);
}
