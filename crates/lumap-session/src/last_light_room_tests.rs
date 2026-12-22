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
    let now = e.sources.time().max(1.0);
    let _ = e.tick_ambient(now);
    e.sync_live_sources();
    e.poll_sources_now(true);
    Arc::clone(e.sources.frame("ll").unwrap())
}

/// The picture `seconds` later, frame by frame: the light eases to where it should be.
fn later(e: &mut Editor, seconds: f64) -> Arc<Frame> {
    let end = e.sources.time() + seconds;
    while e.sources.time() < end {
        let t = e.sources.time() + 0.5;
        e.sources.set_time(t);
        let _ = frame(e);
    }
    frame(e)
}

/// The middle of the wall, above the night glow.
fn wall(f: &Frame) -> u8 {
    f.pixel(i64::from(f.width / 2), i64::from(f.height / 2))[0]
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
fn an_empty_room_starts_the_sunset_early_and_somebody_coming_back_gets_the_light_back() {
    // 22:00 is daylight for a 23:00 bedtime with a 30-minute sunset.
    let mut e = last_light_room(22.0);
    assert!(
        e.presence_wants_camera(),
        "Last Light on the wall wants presence"
    );
    e.feed_presence(0.0, see(0.6));
    let day = later(&mut e, 70.0);
    assert!(
        !e.sources.last_light_room().clock_waits,
        "an hour held by hand waits for no clock"
    );
    assert!(wall(&day) > 120, "daylight wash: {}", wall(&day));

    // An hour with nobody seen: the sunset started after half of it, and is over.
    e.feed_presence(5.0, see(0.0));
    e.feed_presence(3605.0, see(0.0));
    assert_eq!(e.empty_room_minutes(), 60);
    let early = later(&mut e, 30.0);
    assert_eq!(e.sources.last_light_room().empty_minutes, 60);
    assert_eq!(wall(&early), 0, "dark early");

    // Somebody walks in: the room is not empty, and the evening is the clock's again. A dark
    // room wakes only to motion that lasts `wake_secs` (one frame of light is nobody), so
    // they are seen for that long.
    let wake = PresenceConfig::default().wake_secs;
    e.feed_presence(3606.0, see(0.6));
    e.feed_presence(3606.0 + wake + 0.1, see(0.6));
    assert_eq!(e.empty_room_minutes(), 0);
    let first = later(&mut e, 1.0);
    assert!(wall(&first) < 40, "not at once: {}", wall(&first));
    let back = later(&mut e, 65.0);
    assert!(wall(&back) > 120, "daylight again: {}", wall(&back));
}

#[test]
fn without_presence_the_room_is_never_counted_empty() {
    let mut e = last_light_room(22.0);
    e.project.ambient.presence.enabled = false;
    assert!(!e.presence_wants_camera());
    e.feed_presence(0.0, see(0.0));
    e.feed_presence(3600.0, see(0.0));
    let f = later(&mut e, 70.0);
    assert_eq!(e.sources.last_light_room().empty_minutes, 0);
    assert!(wall(&f) > 120, "the clock's daylight: {}", wall(&f));
}

#[test]
fn evening_wind_down_and_last_light_make_one_night() {
    // 02:00, the wind-down on by hand: the night glow is as bright on the wall as without it.
    let mut e = last_light_room(2.0);
    e.project.night_mode.max_luminance = 0.3;
    let alone = brightest_red(&later(&mut e, 5.0));
    e.project.night_mode.enabled = true;
    let drawn = brightest_red(&later(&mut e, 5.0));
    let over = e.sources.last_light_room().over;
    assert!((over.dims_to - 0.3).abs() < 1e-6, "{over:?}");
    let on_the_wall = f32::from(drawn) * over.dims_to;
    assert!(
        (on_the_wall - f32::from(alone)).abs() < 3.0,
        "{on_the_wall} on the wall, {alone} by itself"
    );
    // A Path Light finds something to light where this light is black.
    let now = e.sources.time();
    assert!(e.trigger_path_light(now, 60.0, 0.1, 0.9, Vec::new()));
    let lit = later(&mut e, 5.0);
    let seen = f32::from(wall(&lit)) * e.sources.last_light_room().over.dims_to;
    assert!((seen - 25.5).abs() < 4.0, "a tenth of the light: {seen}");
}

#[test]
fn a_room_asleep_wakes_to_a_dark_wall_not_to_a_bright_one() {
    // By day, asleep under the wind-down since a minute without anybody moving.
    let mut e = last_light_room(12.0);
    e.project.ambient.presence.enabled = false;
    e.project.night_mode.enabled = true;
    e.project.night_mode.sleep_after_minutes = 1;
    let _ = later(&mut e, 90.0);
    assert!(e.night_status().asleep);
    assert!(e.sources.last_light_room().asleep);
    // The wall comes back in two seconds; the light on it takes its minute.
    e.project.night_mode.sleep_after_minutes = 0;
    let first = later(&mut e, 3.0);
    assert!(!e.night_status().asleep);
    assert!(wall(&first) < 60, "not at once: {}", wall(&first));
    assert!(wall(&later(&mut e, 65.0)) > 120);
}

#[test]
fn the_projector_s_scan_gives_last_light_its_ledges() {
    // 22:48: three fifths down. A plain wall has a little light at its top, none in its middle;
    // a ledge there still holds some.
    let mut e = last_light_room(22.8);
    let plain = later(&mut e, 70.0);
    assert!(e.sources.last_light_room().scans.is_empty());
    let on_the_ledge = |f: &Frame| {
        let x = f64::from(f.width) * 0.35;
        f.pixel(x as i64, i64::from(f.height / 2) - 1)[0]
    };
    assert!(on_the_ledge(&plain) < 60, "{}", on_the_ledge(&plain));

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
    let shaped = later(&mut e, 2.0);
    let told = e
        .sources
        .last_light_room()
        .scans
        .get("ll")
        .cloned()
        .unwrap();
    assert_eq!(told.ledges.len(), 1, "the scan's shelf");
    assert!(
        on_the_ledge(&shaped) > 90,
        "the shelf holds the light: {}",
        on_the_ledge(&shaped)
    );
    // The same scan is worked out once.
    let again = last_light_scan(&e.scans.get("left").unwrap());
    assert!(Arc::ptr_eq(&told, &again));
}
