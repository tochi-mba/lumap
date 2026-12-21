#![allow(clippy::unwrap_used)]

use super::*;
use crate::state::ambient_presence::PresenceReading;
use lumap_core::geom::Vec2;
use lumap_core::presence::PresenceConfig;
use lumap_core::project::{demo_project, Source, SourceKind};
use lumap_sources::last_light_src::mark_last_light_source;
use lumap_sources::Frame;
use lumap_vision::room_features::{FeatureKind, RoomFeature};

/// The demo show with a Last Light on the left wall, presence switched on, and the hour held
/// at `hour` (bedtime 23:00, a 30-minute sunset, the sunset early after 30 empty minutes).
fn last_light_room(hour: f64) -> Editor {
    let mut p = demo_project();
    p.sources.push(Source {
        id: "ll".into(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    mark_last_light_source(&mut p, "ll");
    let wall = p.surfaces.iter_mut().find(|s| s.id == "wall-left").unwrap();
    wall.source = "ll".into();
    wall.visible = true;
    p.ambient.presence = PresenceConfig {
        enabled: true,
        ..PresenceConfig::default()
    };
    let mut e = Editor::new(p, None);
    e.hold_hour(Some(hour));
    e
}

/// One frame of the editor as the app runs it: the ambient tick (which tells Last Light the
/// room), the project handed to the live sources (the frame's `sync_live_sources`, which is
/// what turns the marked solid into a Last Light), then every source drawn.
fn frame(e: &mut Editor) -> Arc<Frame> {
    let _ = e.tick_ambient(1.0);
    e.sync_live_sources();
    e.poll_sources_now(true);
    Arc::clone(e.sources.frame("ll").unwrap())
}

/// The bottom-left corner, far from the night glow at the floor's middle.
fn corner(f: &Frame) -> [u8; 4] {
    f.pixel(0, i64::from(f.height) - 1)
}

fn brightest_red(f: &Frame) -> u8 {
    f.rgba.chunks_exact(4).map(|p| p[0]).max().unwrap_or(0)
}

#[allow(clippy::unnecessary_wraps)] // what `feed_presence` takes
fn see(motion: f64) -> Option<PresenceReading> {
    Some(PresenceReading {
        motion,
        at: Some([0.5, 0.5]),
    })
}

#[test]
fn an_empty_room_brings_last_light_s_sunset_forward_and_somebody_coming_back_puts_it_back() {
    // 22:00 is daylight for a 23:00 bedtime with a 30-minute sunset.
    let mut e = last_light_room(22.0);
    assert!(
        e.presence_wants_camera(),
        "Last Light on the wall wants presence"
    );
    e.feed_presence(0.0, see(0.6));
    let day = frame(&mut e);
    assert!(corner(&day)[0] > 150, "daylight wash: {:?}", corner(&day));

    // An hour with nobody seen: 45 minutes early, the sunset runs 21:45 to 22:15, half way
    // up at 22:00, so the floor is dark.
    e.feed_presence(5.0, see(0.0));
    e.feed_presence(3605.0, see(0.0));
    assert_eq!(e.empty_room_minutes(), 60);
    let early = frame(&mut e);
    assert_eq!(e.sources.last_light_room().empty_minutes, 60);
    assert_eq!(corner(&early), [0, 0, 0, 255], "the floor went dark early");

    // Somebody walks in: the room is not empty, and the evening is the clock's again. A dark
    // room wakes only to motion that lasts `wake_secs` (one frame of light is nobody), so
    // they are seen for that long.
    let wake = PresenceConfig::default().wake_secs;
    e.feed_presence(3606.0, see(0.6));
    e.feed_presence(3606.0 + wake + 0.1, see(0.6));
    assert_eq!(e.empty_room_minutes(), 0);
    let back = frame(&mut e);
    assert!(
        corner(&back)[0] > 150,
        "daylight again: {:?}",
        corner(&back)
    );
}

#[test]
fn without_presence_the_room_is_never_counted_empty() {
    let mut e = last_light_room(22.0);
    e.project.ambient.presence.enabled = false;
    assert!(!e.presence_wants_camera());
    e.feed_presence(0.0, see(0.0));
    e.feed_presence(3600.0, see(0.0));
    let f = frame(&mut e);
    assert_eq!(e.sources.last_light_room().empty_minutes, 0);
    assert!(
        corner(&f)[0] > 150,
        "the clock's daylight: {:?}",
        corner(&f)
    );
}

#[test]
fn the_projector_s_scan_gives_last_light_its_ledges() {
    // 22:48: the sunset is 60 % up, past everything a plain wall holds; only a ledge stays lit.
    let mut e = last_light_room(22.8);
    let plain = frame(&mut e);
    assert!(
        brightest_red(&plain) < 40,
        "a plain wall is dark but for the night glow: {}",
        brightest_red(&plain)
    );
    assert!(e.sources.last_light_room().scans.is_empty());

    let mut scan = crate::scan::leaning_scan("left");
    scan.features = vec![RoomFeature {
        normal: [0.0, -1.0],
        score: 1.0,
        ..RoomFeature::from_outline(
            "ledge-1",
            FeatureKind::Ledge,
            vec![
                Vec2::new(0.1, 0.5),
                Vec2::new(0.6, 0.5),
                Vec2::new(0.6, 0.52),
                Vec2::new(0.1, 0.52),
            ],
        )
    }];
    e.scans.put(scan);
    let shaped = frame(&mut e);
    let told = e
        .sources
        .last_light_room()
        .scans
        .get("ll")
        .cloned()
        .unwrap();
    assert_eq!(told.ledges.len(), 1, "the scan's shelf");
    assert!(
        brightest_red(&shaped) > 150,
        "the shelf holds the light: {}",
        brightest_red(&shaped)
    );
    // The same scan is worked out once.
    let again = last_light_scan(&e.scans.get("left").unwrap());
    assert!(Arc::ptr_eq(&told, &again));
}
