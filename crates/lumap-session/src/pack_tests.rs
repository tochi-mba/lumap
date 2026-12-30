//! Unit tests for portable show packing (folder and ZIP STORE, relative paths, non-overwrite,
//! missing files, optional scans, and cancellation cleanup).

use super::*;
use lumap_core::project::{Output, Playback, Source};
use lumap_core::soundtrack::Track;

fn make_show_with_outside_media() -> (tempfile::TempDir, tempfile::TempDir, PathBuf) {
    let show_dir = tempfile::tempdir().unwrap();
    let media_dir = tempfile::tempdir().unwrap();
    let img_path = media_dir.path().join("logo.png");
    let vid_path = media_dir.path().join("holiday.mp4");
    let song_path = media_dir.path().join("theme.mp3");
    let frames_dir = media_dir.path().join("frames");
    let scan_dir = media_dir.path().join("room.scan");
    fs::write(&img_path, b"PNGDATA").unwrap();
    fs::write(&vid_path, b"MP4DATA123").unwrap();
    fs::write(&song_path, b"MP3DATA").unwrap();
    fs::create_dir(&frames_dir).unwrap();
    fs::write(frames_dir.join("0001.png"), b"F1").unwrap();
    fs::write(frames_dir.join("0002.png"), b"F2").unwrap();
    fs::create_dir(&scan_dir).unwrap();
    fs::write(scan_dir.join("scan.toml"), b"ok = true\n").unwrap();

    let mut project = Project {
        name: "Bedroom show".into(),
        ..Project::default()
    };
    project.outputs.push(Output {
        id: "main".into(),
        width: 1280,
        height: 720,
        enabled: true,
        blend: lumap_core::blend::EdgeBlend::none(),
        color: lumap_core::project::ColorAdjust::default(),
        placement: None,
        overlay: None,
        scan: Some(scan_dir.to_string_lossy().into_owned()),
        display: None,
    });
    project.sources.push(Source {
        id: "logo".into(),
        kind: SourceKind::Image {
            path: img_path.to_string_lossy().into_owned(),
        },
    });
    project.sources.push(Source {
        id: "logo-dup".into(),
        kind: SourceKind::Image {
            path: img_path.to_string_lossy().into_owned(),
        },
    });
    project.sources.push(Source {
        id: "holiday".into(),
        kind: SourceKind::Video {
            path: vid_path.to_string_lossy().into_owned(),
            playback: Playback::default(),
        },
    });
    project.sources.push(Source {
        id: "seq".into(),
        kind: SourceKind::Sequence {
            path: frames_dir.to_string_lossy().into_owned(),
            fps: 12.0,
            playback: Playback::default(),
        },
    });
    project.sources.push(Source {
        id: "gone".into(),
        kind: SourceKind::Image {
            path: media_dir
                .path()
                .join("missing.png")
                .to_string_lossy()
                .into(),
        },
    });
    project.soundtrack.tracks.push(Track {
        path: song_path.to_string_lossy().into_owned(),
        title: "Theme".into(),
        seconds: 10.0,
    });
    let show_path = show_dir.path().join("bedroom.lumap.toml");
    project.save(&show_path).unwrap();
    (show_dir, media_dir, show_path)
}

#[test]
fn packs_outside_media_into_folder_with_relative_paths_and_skips_scan_by_default() {
    let (_show_dir, media_dir, show_path) = make_show_with_outside_media();
    let out_dir = tempfile::tempdir().unwrap();
    let dest = out_dir.path().join("bedroom-pack");

    let summary = pack_show(&show_path, &dest, PackOptions::default()).unwrap();
    assert_eq!(summary.show_name, "Bedroom show");
    assert_eq!(summary.dest, dest);
    assert_eq!(summary.missing, vec!["missing.png"]);
    assert_eq!(summary.file_count, 5); // logo, holiday, 0001, 0002, theme (deduped logo!)
    assert!(summary.line().contains("Bedroom show: 5 files,"));
    assert!(summary
        .line()
        .contains("1 file is missing and will be left out: missing.png."));

    // Remove the original media folder to prove the packed copy is self-contained.
    drop(media_dir);
    let packed_show = Project::load(&dest.join("bedroom.lumap.toml")).unwrap();
    assert_eq!(packed_show.sources[0].kind, packed_show.sources[1].kind);
    let SourceKind::Image { path: logo_rel } = &packed_show.sources[0].kind else {
        panic!("expected Image");
    };
    assert_eq!(logo_rel, "media/logo.png");
    assert_eq!(fs::read(dest.join(logo_rel)).unwrap(), b"PNGDATA");
    let SourceKind::Sequence { path: seq_rel, .. } = &packed_show.sources[3].kind else {
        panic!("expected Sequence");
    };
    assert_eq!(seq_rel, "media/frames");
    assert_eq!(fs::read(dest.join("media/frames/0001.png")).unwrap(), b"F1");
    assert_eq!(packed_show.soundtrack.tracks[0].path, "media/theme.mp3");
    assert!(!dest.join("scans").exists());

    // Packing again to the same destination never overwrites.
    let second = pack_show(&show_path, &dest, PackOptions::default()).unwrap();
    assert_eq!(second.dest, out_dir.path().join("bedroom-pack (2)"));
}

#[test]
fn packs_with_scan_into_valid_zip_store_archive() {
    let (_show_dir, _media_dir, show_path) = make_show_with_outside_media();
    let out_dir = tempfile::tempdir().unwrap();
    let requested = out_dir.path().join("bedroom-pack");
    let summary = pack_show(
        &show_path,
        &requested,
        PackOptions {
            zip: true,
            with_scan: true,
            cancel: None,
        },
    )
    .unwrap();
    assert_eq!(summary.dest, out_dir.path().join("bedroom-pack.zip"));
    assert_eq!(summary.file_count, 6); // includes scans/room.scan/scan.toml
    let bytes = fs::read(&summary.dest).unwrap();
    assert_eq!(&bytes[0..4], b"PK\x03\x04");
    assert!(bytes.windows(4).any(|w| w == b"PK\x01\x02"));
    assert!(bytes.windows(4).any(|w| w == b"PK\x05\x06"));
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("media/logo.png"));
    assert!(text.contains("scans/room.scan/scan.toml"));
    assert!(text.contains("bedroom.lumap.toml"));
    assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
}

#[test]
fn cancel_cleans_up_half_made_pack() {
    let (_show_dir, _media_dir, show_path) = make_show_with_outside_media();
    let out_dir = tempfile::tempdir().unwrap();
    let dest = out_dir.path().join("cancelled");
    let cancel = AtomicBool::new(true);
    let err = pack_show(
        &show_path,
        &dest,
        PackOptions {
            zip: false,
            with_scan: false,
            cancel: Some(&cancel),
        },
    )
    .unwrap_err();
    assert!(err.contains("stopped"), "{err}");
    assert!(!dest.exists(), "cancelled folder pack must be removed");

    let zip_dest = out_dir.path().join("cancelled.zip");
    let _ = pack_show(
        &show_path,
        &zip_dest,
        PackOptions {
            zip: true,
            with_scan: false,
            cancel: Some(&cancel),
        },
    )
    .unwrap_err();
    assert!(!zip_dest.exists(), "cancelled zip pack must be removed");
}

#[test]
fn formats_bytes_human_readably() {
    assert_eq!(format_bytes(0), "0 B");
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(4 * 1024), "4 KB");
    assert_eq!(format_bytes(380 * 1024 * 1024), "380 MB");
    assert_eq!(format_bytes(1_288_490_189), "1.2 GB");
}
