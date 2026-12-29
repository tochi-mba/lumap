//! A change by hand outlives a restart and ends when it said it would.

use super::*;
use crate::state::ambient_presence::TakeoverEnd;
use crate::state::ambient_studio::RoomMode;
use lumap_core::project::{day_part, demo_project};

#[test]
fn manual_override_survives_restart_and_expires_at_evening_or_on_relaunch() {
    let dir = tempfile::tempdir().unwrap();
    let room_file = dir.path().join("ambient-room.toml");

    let mut p1 = demo_project();
    let surf = p1.surfaces[0].id.clone();
    let src = p1.sources[0].id.clone();
    p1.ambient.pieces.clear();
    let mut e1 = Editor::new(p1, None);
    e1.use_room_file(room_file.clone());
    e1.ambient_put(Put {
        id: "evening".into(),
        hours: Some(Some(day_part("evening").unwrap().hours)),
        ..Put {
            id: String::new(),
            surface: surf,
            content: Content::Source(src),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        }
    })
    .unwrap();
    e1.ambient_settings(|a| a.enabled = true);
    e1.fixed_clock_secs = Some(12.0 * 3600.0);
    e1.tick_show(0.0);
    assert!(e1.ambient_settings(|a| a.level = 0.35));
    assert_eq!(e1.takeover_view().unwrap().yours, "Yours until Evening");
    e1.flush_disk_writer();

    // Relaunch at 15:00: override is kept, level is still 0.35.
    let mut p2 = demo_project();
    p2.ambient.pieces.clear();
    let mut e2 = Editor::new(p2, None);
    e2.fixed_clock_secs = Some(15.0 * 3600.0);
    e2.use_room_file(room_file.clone());
    e2.tick_show(0.0);
    assert!(e2.presence.takeover.is_some());
    assert_eq!(e2.project.ambient.level, 0.35);
    assert_eq!(e2.takeover_view().unwrap().yours, "Yours until Evening");

    // Relaunch at 20:30 (past Evening): override expired while closed, restores level and Evening.
    let mut p3 = demo_project();
    p3.ambient.pieces.clear();
    let mut e3 = Editor::new(p3, None);
    e3.fixed_clock_secs = Some(20.5 * 3600.0);
    e3.use_room_file(room_file);
    e3.tick_show(0.0);
    assert!(e3.presence.takeover.is_none());
    assert_eq!(e3.project.ambient.level, 1.0);
    assert_eq!(e3.current_ambient_pieces()[0].0.id, "evening");
}

#[test]
fn off_override_returns_to_auto_at_next_part_and_atmosphere_respects_end_choice() {
    let mut e = Editor::new(demo_project(), None);
    let surf = e.project.surfaces[0].id.clone();
    let src = e.project.sources[0].id.clone();
    e.ambient_put(Put {
        id: "evening".into(),
        hours: Some(Some(day_part("evening").unwrap().hours)),
        ..Put {
            id: String::new(),
            surface: surf,
            content: Content::Source(src),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        }
    })
    .unwrap();
    e.ambient_settings(|a| a.enabled = true);
    e.fixed_clock_secs = Some(12.0 * 3600.0);
    e.tick_show(0.0);
    assert!(e.set_room_mode(RoomMode::Off));
    assert!(!e.project.ambient.enabled);
    assert_eq!(e.takeover_view().unwrap().yours, "Yours until Evening");

    e.fixed_clock_secs = Some(20.0 * 3600.0);
    e.tick_show(1.0);
    assert!(e.presence.takeover.is_none());
    assert!(e.project.ambient.enabled);
    assert_eq!(e.room_mode(), RoomMode::Auto);

    // Picking Sunlit loft (Day + Night) pins day pieces until Dusk without freezing clock.
    e.fixed_clock_secs = Some(12.0 * 3600.0);
    assert!(e.apply_ambient_preset(AmbientPreset::LivingLoft));
    assert_eq!(e.takeover_view().unwrap().end, TakeoverEnd::UntilNextPart);
    e.tick_show(2.0);
    assert_eq!(e.ambient_time, Some(12.0));
}
