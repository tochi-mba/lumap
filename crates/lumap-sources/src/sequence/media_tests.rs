//! Tests of what opens and how it looks: colour profiles, half-copied photos, formats lumap
//! cannot open, the order of frames, shrinking and "Deep blacks". Every picture is made here.

use super::colour::{Correction, NOTICED};
use super::files::{self, JpegEnd};
use super::*;
use image::ImageEncoder;
use std::cmp::Ordering;

/// An ICC profile with these colorants (XYZ under D50) and one tone curve for all channels.
fn profile(colorants: [[f64; 3]; 3], curve: &[u8]) -> Vec<u8> {
    let fixed = |v: f64| ((v * 65_536.0).round() as i32).to_be_bytes();
    let mut tags: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    for (name, c) in [*b"rXYZ", *b"gXYZ", *b"bXYZ"].into_iter().zip(colorants) {
        let mut data = b"XYZ \0\0\0\0".to_vec();
        data.extend(c.into_iter().flat_map(fixed));
        tags.push((name, data));
    }
    for name in [*b"rTRC", *b"gTRC", *b"bTRC"] {
        tags.push((name, curve.to_vec()));
    }
    let mut icc = vec![0u8; 128];
    icc[12..16].copy_from_slice(b"mntr");
    icc[16..20].copy_from_slice(b"RGB ");
    icc[20..24].copy_from_slice(b"XYZ ");
    icc[36..40].copy_from_slice(b"acsp");
    icc.extend((tags.len() as u32).to_be_bytes());
    let mut at = 132 + tags.len() * 12;
    for (name, data) in &tags {
        icc.extend(name);
        icc.extend((at as u32).to_be_bytes());
        icc.extend((data.len() as u32).to_be_bytes());
        at += data.len();
    }
    for (_, data) in tags {
        icc.extend(data);
    }
    let size = (icc.len() as u32).to_be_bytes();
    icc[..4].copy_from_slice(&size);
    icc
}

/// The sRGB tone curve, as an iPhone's profile stores it (`para`, shape 3).
fn srgb_curve() -> Vec<u8> {
    let mut data = b"para\0\0\0\0\0\x03\0\0".to_vec();
    for v in [2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045] {
        data.extend(((v * 65_536.0_f64).round() as i32).to_be_bytes());
    }
    data
}

fn gamma_curve(gamma: f64) -> Vec<u8> {
    let mut data = b"curv\0\0\0\0\0\0\0\x01".to_vec();
    data.extend(((gamma * 256.0).round() as u16).to_be_bytes());
    data
}

const SRGB: [[f64; 3]; 3] = [
    [0.4361, 0.2225, 0.0139],
    [0.3851, 0.7169, 0.0971],
    [0.1431, 0.0606, 0.7141],
];
const DISPLAY_P3: [[f64; 3]; 3] = [
    [0.5151, 0.2412, -0.0011],
    [0.2920, 0.6922, 0.0419],
    [0.1571, 0.0666, 0.7841],
];
const PROPHOTO: [[f64; 3]; 3] = [
    [0.7977, 0.2880, 0.0],
    [0.1352, 0.7119, 0.0],
    [0.0313, 0.0001, 0.8249],
];

fn png_with(icc: Option<Vec<u8>>, px: [u8; 4], path: &Path) {
    let mut out = Vec::new();
    let mut enc = image::codecs::png::PngEncoder::new(&mut out);
    if let Some(icc) = icc {
        enc.set_icc_profile(icc).unwrap();
    }
    enc.write_image(&px.repeat(16), 4, 4, image::ExtendedColorType::Rgba8)
        .unwrap();
    std::fs::write(path, out).unwrap();
}

fn close(a: [u8; 4], b: [u8; 4], within: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= within)
}

/// What Display P3 stores for a colour an sRGB screen shows as 230,30,30 and 30,200,60 (worked
/// out with the published matrices), and what lumap showed before for them: the stored values.
#[test]
fn a_display_p3_photo_and_frame_come_out_in_srgb() {
    let dir = tempfile::tempdir().unwrap();
    let icc = profile(DISPLAY_P3, &srgb_curve());
    for (stored, shown) in [
        ([211, 55, 45, 255], [230, 30, 30, 255]),
        ([95, 197, 81, 128], [30, 200, 60, 128]),
        ([255, 255, 255, 255], [255, 255, 255, 255]),
        ([128, 128, 128, 255], [128, 128, 128, 255]),
        ([0, 0, 0, 0], [0, 0, 0, 0]),
    ] {
        let path = dir.path().join("p3.png");
        png_with(Some(icc.clone()), stored, &path);
        for f in [load_photo(&path), load_oriented_frame(&path)] {
            let got = f.unwrap().pixel(1, 1);
            assert!(close(got, shown, 2), "{stored:?} came out {got:?}");
        }
    }
    // The strongest P3 red is more than sRGB has: it is clipped to the nearest, not wrapped.
    let path = dir.path().join("strong.png");
    png_with(Some(icc.clone()), [255, 0, 0, 255], &path);
    assert!(close(
        load_photo(&path).unwrap().pixel(0, 0),
        [255, 0, 0, 255],
        1
    ));
    // The same from a JPEG, which has the profile in a part of its own.
    let mut jpeg = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 100);
    enc.set_icc_profile(icc).unwrap();
    enc.write_image(
        &[211u8, 55, 45].repeat(256),
        16,
        16,
        image::ExtendedColorType::Rgb8,
    )
    .unwrap();
    let path = dir.path().join("p3.jpg");
    std::fs::write(&path, jpeg).unwrap();
    let got = load_photo(&path).unwrap().pixel(8, 8);
    assert!(close(got, [230, 30, 30, 255], 5), "{got:?}");
}

#[test]
fn an_srgb_profile_changes_nothing_and_a_wide_one_opens() {
    let dir = tempfile::tempdir().unwrap();
    assert!(Correction::from_icc(&profile(SRGB, &srgb_curve())).is_none());
    // A camera's plain 2.2 curve is a real difference in the shadows, and is followed.
    assert!(Correction::from_icc(&profile(SRGB, &gamma_curve(2.2))).is_some());
    let path = dir.path().join("srgb.png");
    png_with(
        Some(profile(SRGB, &srgb_curve())),
        [230, 30, 30, 255],
        &path,
    );
    assert_eq!(load_photo(&path).unwrap().pixel(0, 0), [230, 30, 30, 255]);
    // ProPhoto: far wider than sRGB. White stays white and a strong green is clipped.
    let wide = profile(PROPHOTO, &gamma_curve(1.8));
    png_with(Some(wide.clone()), [255, 255, 255, 255], &path);
    assert!(close(load_photo(&path).unwrap().pixel(0, 0), [255; 4], 1));
    png_with(Some(wide), [0, 255, 0, 255], &path);
    let got = load_photo(&path).unwrap().pixel(0, 0);
    assert!(got[1] == 255 && got[0] == 0, "{got:?}");
    const { assert!(NOTICED < 5) };
}

#[test]
fn a_broken_profile_never_stops_a_picture() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken.png");
    let good = profile(DISPLAY_P3, &srgb_curve());
    // Cut off anywhere, it is left out (the last tag is needed whole) and nothing panics.
    for len in 0..good.len() {
        assert!(Correction::from_icc(&good[..len]).is_none(), "{len} bytes");
    }
    // Any byte of it wrong: whatever is made of it, it is made without a panic.
    for i in 0..good.len() {
        for wrong in [0, 0x7F, 0xFF] {
            let mut icc = good.clone();
            icc[i] = wrong;
            if let Some(c) = Correction::from_icc(&icc) {
                c.apply(&mut [9, 200, 30, 255, 255, 0, 255, 0]);
            }
        }
    }
    let flat = profile(DISPLAY_P3, b"curv\0\0\0\0\0\0\0\x02\0\0\0\0");
    let black = profile([[0.0; 3]; 3], &srgb_curve());
    let mut cmyk = good.clone();
    cmyk[16..20].copy_from_slice(b"CMYK");
    for icc in [
        flat,
        black,
        cmyk,
        good[..200].to_vec(),
        b"not a profile".to_vec(),
    ] {
        png_with(Some(icc), [211, 55, 45, 255], &path);
        assert_eq!(load_photo(&path).unwrap().pixel(0, 0), [211, 55, 45, 255]);
    }
}

/// A JPEG with picture in every part of it.
fn busy_jpeg() -> Vec<u8> {
    let img = image::RgbImage::from_fn(160, 120, |x, y| {
        let v = (x * 7 + y * 13 + (x * y) % 31 * 5) % 256;
        image::Rgb([v as u8, (v / 2 + 60) as u8, 255 - v as u8])
    });
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
        .encode_image(&img)
        .unwrap();
    out
}

#[test]
fn a_half_copied_photo_is_refused_and_one_with_more_after_its_end_opens() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("photo.jpg");
    let whole = busy_jpeg();
    assert!(whole.ends_with(&[0xFF, 0xD9]));
    let refused = |bytes: &[u8]| {
        std::fs::write(&path, bytes).unwrap();
        match load_photo(&path) {
            Ok(_) => false,
            Err(e) => {
                let why = e.to_string();
                assert!(why.contains(HALF_COPIED), "{why}");
                true
            }
        }
    };
    for tenths in [1, 3, 5, 7, 9] {
        let cut = whole.len() * tenths / 10;
        assert!(refused(&whole[..cut]), "{tenths} tenths of it");
        // A copy that made room for the whole file first and then stopped.
        let mut empty_end = whole[..cut].to_vec();
        empty_end.resize(whole.len(), 0);
        assert!(refused(&empty_end), "{tenths} tenths, then nothing");
    }
    assert!(!refused(&whole));
    // Decoding the half-copied file directly succeeds with a flat lower corner (the non-strict
    // decoder fault that `load_photo` guards against, reused once mending gives up waiting).
    std::fs::write(&path, &whole[..whole.len() / 2]).unwrap();
    let half = load_photo_allowing_half(&path).unwrap();
    assert_eq!((half.width, half.height), (160, 120));
    let corner = half.pixel(i64::from(half.width - 1), i64::from(half.height - 1));
    assert_eq!(
        half.pixel(i64::from(half.width - 32), i64::from(half.height - 8)),
        corner
    );
    // Some cameras leave the end mark out, or put bytes, a second picture (MPO) or a short
    // film (motion photos) after it.
    assert!(!refused(&whole[..whole.len() - 2]), "no end mark");
    for more in [
        vec![0u8; 4096],
        whole.clone(),
        b"\0\0\0\x18ftypmp42".to_vec(),
    ] {
        assert!(!refused(&[whole.clone(), more].concat()));
    }
    let f = load_photo(&path).unwrap();
    assert_eq!((f.width, f.height), (160, 120), "the first picture");
}

#[test]
fn a_photo_sent_in_passes_needs_all_of_them() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("passes.jpg");
    // Start, a progressive frame header (6 bytes long with its size), a scan, some data.
    let parts = [0xFF, 0xD8, 0xFF, 0xC2, 0, 6, 1, 2, 3, 4, 0xFF, 0xDA, 0, 2];
    let data = [0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD0, 0x56];
    let end = |bytes: &[u8]| {
        std::fs::write(&path, bytes).unwrap();
        files::jpeg_end(&path).unwrap()
    };
    assert_eq!(end(&[&parts[..], &data[..]].concat()), JpegEnd::Missing);
    assert_eq!(
        end(&[&parts[..], &data[..], &[0xFF, 0xD9][..]].concat()),
        JpegEnd::Reached
    );
    assert_eq!(end(b"\x89PNG not a jpeg"), JpegEnd::Reached);
}

#[test]
fn a_format_lumap_cannot_open_is_named_whatever_the_file_is_called() {
    let dir = tempfile::tempdir().unwrap();
    let starts: [(&str, &[u8]); 7] = [
        ("HEIC", b"\0\0\0\x18ftypheic\0\0\0\0mif1heic"),
        ("HEIC", b"\0\0\0\x18ftypmif1\0\0\0\0mif1heic"),
        ("AVIF", b"\0\0\0\x18ftypmif1\0\0\0\0mif1avif"),
        ("WebP", b"RIFF\x10\0\0\0WEBPVP8 "),
        ("TIFF", b"II*\0\x08\0\0\0"),
        ("TIFF", b"MM\0*\0\0\0\x08"),
        ("BMP", b"BM\x46\0\0\0\0\0\0\0\x36\0\0\0"),
    ];
    for (name, start) in starts {
        for file in ["x.jpg", "x.png", "x.bin"] {
            let path = dir.path().join(file);
            std::fs::write(&path, start).unwrap();
            let why = load_photo(&path).unwrap_err().to_string();
            assert!(why.contains(&files::cannot_open(name)), "{file}: {why}");
        }
    }
    // By its name, when what it starts with says nothing.
    let path = dir.path().join("x.HEIC");
    std::fs::write(&path, b"").unwrap();
    let why = load_photo(&path).unwrap_err().to_string();
    assert!(
        why.contains("lumap cannot open HEIC pictures yet. Save it as JPEG or PNG and add that."),
        "{why}"
    );
    // A JPEG called .heic is a JPEG.
    std::fs::write(&path, busy_jpeg()).unwrap();
    assert!(load_photo(&path).is_ok());
    // A folder of them says so too.
    let folder = dir.path().join("frames");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("a1.webp"), b"").unwrap();
    let why = scan_folder(&folder).unwrap_err().to_string();
    assert!(
        why.contains("no PNG or JPEG") && why.contains("WebP"),
        "{why}"
    );
}

#[test]
fn frames_play_in_the_order_a_person_counts() {
    let mut names = [
        "frame10.png",
        "Frame2.png",
        "frame1.png",
        "frame20260101120000000000000000002.png",
        "frame20260101120000000000000000001.png",
        "frame002b.png",
        "frame11.png",
        "frame3.png",
        "a.png",
    ]
    .map(PathBuf::from);
    names.sort_by(|a, b| numbered_order(a, b));
    let sorted: Vec<_> = names.iter().map(|p| p.to_str().unwrap()).collect();
    assert_eq!(
        sorted,
        [
            // Capitals come first, as in the plain order.
            "Frame2.png",
            "a.png",
            "frame1.png",
            "frame002b.png",
            "frame3.png",
            "frame10.png",
            "frame11.png",
            "frame20260101120000000000000000001.png",
            "frame20260101120000000000000000002.png",
        ]
    );
    // Names that count the same still have one order.
    let (a, b) = (Path::new("a1.png"), Path::new("a01.png"));
    assert_ne!(numbered_order(a, b), Ordering::Equal);
    assert_eq!(numbered_order(a, b), numbered_order(b, a).reverse());

    // From a real folder, through the source a show plays.
    let dir = tempfile::tempdir().unwrap();
    for i in 1..=12u8 {
        image::RgbaImage::from_pixel(2, 2, image::Rgba([i, 0, 0, 255]))
            .save(dir.path().join(format!("shot{i}.png")))
            .unwrap();
    }
    let mut s = SequenceSource::open(dir.path(), 10.0, Playback::default()).unwrap();
    for i in 0..12u8 {
        let f = s.frame(f64::from(i) * 0.1 + 0.05).unwrap();
        assert_eq!(f.pixel(0, 0)[0], i + 1);
    }
}

#[test]
fn a_frame_still_being_copied_is_held_over_and_the_folder_plays() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..4u8 {
        image::RgbImage::from_pixel(32, 32, image::Rgb([i * 60, i * 60, i * 60]))
            .save(dir.path().join(format!("f{i}.png")))
            .unwrap();
    }
    let whole = busy_jpeg();
    std::fs::remove_file(dir.path().join("f2.png")).unwrap();
    std::fs::write(dir.path().join("f2.jpg"), &whole[..whole.len() / 2]).unwrap();
    let mut s = SequenceSource::open(dir.path(), 10.0, Playback::default()).unwrap();
    let grey = |s: &mut SequenceSource, t: f64| s.frame(t).unwrap().pixel(0, 0)[0];
    assert_eq!(grey(&mut s, 0.0), 0);
    assert_eq!(grey(&mut s, 0.15), 60);
    assert_eq!(grey(&mut s, 0.25), 60, "the one before, not half a picture");
    assert_eq!(grey(&mut s, 0.35), 180);
}

#[test]
fn big_frames_are_averaged_and_no_side_is_over_1920() {
    // Lines one pixel wide: picking pixels gave black and white bands, averaging an even grey.
    let lines = Frame::from_fn(2880, 90, |x, _| {
        let v = if x % 2 == 0 { 0 } else { 200 };
        [v, v, v, 255]
    });
    let small = fit_frame(lines);
    assert_eq!((small.width, small.height), (1920, 60));
    for x in 10..1910 {
        let v = small.pixel(x, 30)[0];
        assert!((60..=140).contains(&v), "{v} at {x}");
    }
    // An upright frame is held to the same length on its tall side.
    let tall = fit_frame(Frame::solid(60, 3840, [10, 20, 30, 255]));
    assert_eq!((tall.width, tall.height), (30, 1920));
    assert_eq!(tall.pixel(15, 900), [10, 20, 30, 255]);
    // The black hidden in clear pixels does not darken the white beside them.
    let cut_out = Frame::from_fn(
        4000,
        4,
        |x, _| {
            if (x / 5) % 2 == 0 {
                [255; 4]
            } else {
                [0; 4]
            }
        },
    );
    let small = fit_frame(cut_out);
    for x in 0..1920 {
        let px = small.pixel(x, 0);
        assert!(px[3] == 0 || px[0] >= 254, "{px:?} at {x}");
    }
    let same = Frame::solid(1920, 1080, [1, 2, 3, 4]);
    assert_eq!(fit_frame(same.clone()), same);
}

#[test]
fn deep_blacks_takes_the_grey_off_a_dark_photo_and_leaves_a_full_one() {
    use super::deep_blacks::{deep_blacks, Levels, MOST_BLACK, MOST_GAIN};
    // From 25 to 180: 25 comes off and the rest is stretched as far as it may be.
    let dark = Frame::from_fn(156, 10, |x, _| {
        let v = 25 + x as u8;
        [v, v, v, 200]
    });
    let levels = Levels::of(&dark);
    assert!((25..=27).contains(&levels.black), "{levels:?}");
    assert!((levels.gain - MOST_GAIN).abs() < 1e-6, "{levels:?}");
    let deep = deep_blacks(&dark);
    assert_eq!(deep.pixel(0, 0), [0, 0, 0, 200]);
    assert!((190..=195).contains(&deep.pixel(155, 0)[0]));
    // Black to white already: nothing moves.
    let full = Frame::from_fn(256, 4, |x, _| [x as u8, x as u8, x as u8, 255]);
    let out = deep_blacks(&full);
    for x in 0..256 {
        assert!(out.pixel(x, 0)[0].abs_diff(x as u8) <= 4, "{x}");
    }
    // Fog keeps most of its light, and an empty or clear picture is left alone.
    let fog = Levels::of(&Frame::solid(8, 8, [150, 150, 150, 255]));
    assert_eq!(fog.black, MOST_BLACK);
    assert_eq!(Levels::of(&Frame::solid(8, 8, [9, 9, 9, 0])), Levels::NONE);
    assert_eq!(Levels::NONE.level(77), 77);
}
