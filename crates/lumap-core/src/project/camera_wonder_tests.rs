//! The ten room wonders as the project knows them: their names in a file, their words, and
//! what each says it reads and answers to.

#![allow(clippy::unwrap_used)]

use super::*;

/// The room wonders, in library order, with their names in a project file.
const WONDERS: [(RoomEffect, &str); 10] = [
    (RoomEffect::Tide, "tide"),
    (RoomEffect::Blueprint, "blueprint"),
    (RoomEffect::LaserSweep, "laser_sweep"),
    (RoomEffect::Frost, "frost"),
    (RoomEffect::WindowLight, "window_light"),
    (RoomEffect::Lanterns, "lanterns"),
    (RoomEffect::Peekaboo, "peekaboo"),
    (RoomEffect::Cobwebs, "cobwebs"),
    (RoomEffect::BlackHole, "black_hole"),
    (RoomEffect::Thunderstorm, "thunderstorm"),
];

#[test]
fn the_room_wonders_come_last_in_the_library_and_round_trip_by_name() {
    let listed: Vec<RoomEffect> = WONDERS.iter().map(|(e, _)| *e).collect();
    assert_eq!(&RoomEffect::ALL[15..], listed.as_slice());
    for (e, name) in WONDERS {
        assert_eq!(serde_json::to_string(&e).unwrap(), format!("\"{name}\""));
        let back: RoomEffect = serde_json::from_str(&format!("\"{name}\"")).unwrap();
        assert_eq!(back, e);
        // Plain ASCII words for the library and its tile.
        assert!(e.label().is_ascii() && e.blurb().is_ascii(), "{e:?}");
        assert!(e.blurb().ends_with('.'), "{e:?}");
    }
    // No two effects share a name in the library.
    for (i, a) in RoomEffect::ALL.iter().enumerate() {
        for b in &RoomEffect::ALL[i + 1..] {
            assert_ne!(a.label(), b.label());
        }
    }
}

#[test]
fn each_wonder_reads_the_scan_moves_with_the_music_and_never_needs_the_camera() {
    for (e, _) in WONDERS {
        assert!(!e.needs_camera(), "{e:?} draws from the scan alone");
        assert!(e.uses_audio(), "{e:?} has a moment on the beat");
        assert!(e.scan_tags().contains(&ScanLayer::Clutter), "{e:?}");
        assert!(!e.scan_tags().is_empty());
        // The camera is opened only for the two that answer to people, and only when asked.
        assert!(!e.watches_camera(false), "{e:?}");
        assert_eq!(e.watches_camera(true), e.uses_live_camera_bonus(), "{e:?}");
    }
    let camera: Vec<RoomEffect> = WONDERS
        .iter()
        .map(|(e, _)| *e)
        .filter(|e| e.uses_live_camera_bonus())
        .collect();
    assert_eq!(camera, [RoomEffect::Frost, RoomEffect::Peekaboo]);
    let controller: Vec<RoomEffect> = WONDERS
        .iter()
        .map(|(e, _)| *e)
        .filter(|e| e.uses_controller())
        .collect();
    // Every one but the window light, which has one sun for everyone.
    assert_eq!(controller.len(), 9);
    assert!(!controller.contains(&RoomEffect::WindowLight));
    assert!(RoomEffect::Frost
        .scan_tags()
        .contains(&ScanLayer::Unreached));
    assert!(RoomEffect::WindowLight
        .scan_tags()
        .contains(&ScanLayer::Relief));
}
