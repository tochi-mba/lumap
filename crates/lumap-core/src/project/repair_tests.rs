use super::super::{Crop, Project};
use crate::autoshow;
use crate::companion::perch::{plan_hop_path, LedgePerch};
use crate::companion::{CompanionConfig, SafeMap};
use crate::params::{ParamAddress, ParamPatch, ParamValue};
use crate::project::IdKind;

/// A show damaged by hand: every number here is one the app used to trust and meet each frame.
const DAMAGED: &str = r#"
schema_version = 2
name = "damaged"
master = nan
music_volume = inf
go_guard = 8.0

[[outputs]]
id = "o"
width = 1280
height = 720

[[sources]]
id = "red"
kind = "solid"
color = [1.0, 0.0, 0.0, 1.0]

[[surfaces]]
id = "s"
output = "o"
source = "red"
opacity = nan
level = 7.0

[surfaces.crop]
x = 0.995
y = 0.0
w = 0.5
h = 1.0

[[surfaces]]
id = "hidden"
output = "o"
source = "red"
opacity = -0.01

[companion]
enabled = true
screen_size = [nan, 0.2]
home = [inf, 0.5]
move_speed = -1.0

[ambient.presence]
motion_threshold = nan

[night_mode]
warmth = nan

[[beatmap.songs]]
path = "song.mp3"
bpm = 1e300
bars = [0.0, nan, 2.0]
energy = [0.5, 0.5, 9.0]
beats = [inf, 0.5]
"#;

#[test]
fn a_damaged_file_opens_with_every_number_in_range_and_says_what_changed() {
    let (p, said) = Project::from_toml_repaired(DAMAGED).unwrap();
    assert_eq!(p.master, 1.0);
    assert_eq!(p.music_volume, 1.0);
    // A number past its range is held to the nearer end, as a live change is: the double-GO
    // guard stays at its longest, not off.
    assert_eq!(p.go_guard, crate::project::MAX_GO_GUARD);
    let s = &p.surfaces[0];
    // Not a number: the default. A number past the end: held there.
    assert_eq!((s.opacity, s.level), (1.0, 1.0));
    // A layer kept just below nothing opens hidden, not at full on the wall.
    assert_eq!(p.surfaces[1].opacity, 0.0);
    assert_eq!(s.crop, Crop::default());
    assert_eq!(p.companion.screen_size, [0.24, 0.2]);
    assert_eq!(p.companion.home, [0.5, 0.5]);
    assert_eq!(p.companion.move_speed, 0.2);
    assert_eq!(p.ambient.presence.motion_threshold, 0.06);
    assert!((p.night_mode.warmth - 0.75).abs() < 1e-6);
    let song = &p.beatmap.songs[0];
    assert_eq!(song.bpm, 0.0);
    assert_eq!(song.bars, vec![0.0, 2.0]);
    assert_eq!(song.energy, vec![0.5, 0.0]);
    assert_eq!(song.beats, vec![0.5]);
    // One plain sentence per repair, each naming what changed.
    for needle in [
        "brightness",
        "music's volume",
        "GO guard",
        "Surface s's opacity",
        "Surface s's level",
        "Surface s's crop",
        "Surface hidden's opacity",
        "companion's screen width",
        "companion's home across",
        "companion's speed",
        "motion_threshold",
        "Night mode",
        "tempo of song.mp3",
        "bar or beat times of song.mp3",
        "loudness",
    ] {
        assert!(
            said.iter().any(|s| s.contains(needle)),
            "{needle}: {said:?}"
        );
    }
    assert_eq!(said.len(), 15, "{said:?}");
    let guard = said.iter().find(|s| s.contains("GO guard")).unwrap();
    assert!(guard.contains("held to 5"), "{guard}");
    let opacity = said
        .iter()
        .find(|s| s.contains("Surface s's opacity"))
        .unwrap();
    assert!(opacity.contains("not a number"), "{opacity}");
    // `from_toml` repairs the same way; a repaired project needs nothing more.
    let mut again = Project::from_toml(DAMAGED).unwrap();
    assert_eq!(again.companion.screen_size, [0.24, 0.2]);
    assert!(again.repair().is_empty());
}

/// A show whose room, music and cue times were written as `nan` and `inf` by hand.
const NOT_NUMBERS: &str = r#"
schema_version = 2
name = "not numbers"

[[outputs]]
id = "o"
width = 1280
height = 720

[[sources]]
id = "red"
kind = "solid"
color = [1.0, 0.0, 0.0, 1.0]

[[surfaces]]
id = "s"
output = "o"
source = "red"

[[cues]]
id = "a"
fade_seconds = inf
follow_seconds = nan

[[cues]]
id = "b"
fade_seconds = nan

[soundtrack]
crossfade = nan
length = inf

[[soundtrack.tracks]]
path = "song.mp3"
seconds = nan

[ambient]
enabled = true
fade_seconds = nan
after_seconds = inf
sound_level = nan
part_cross_minutes = -inf

[ambient.presence]
motion_threshold = inf
stay_threshold = nan
rest_level = -inf

[[ambient.pieces]]
id = "clock"
surface = "s"
source = "red"
opacity = nan

[ambient.pieces.zone]
x = 0.1
y = nan
w = inf
h = 0.2
"#;

#[test]
fn nan_and_inf_anywhere_open_as_defaults_and_each_is_said() {
    let (p, said) = Project::from_toml_repaired(NOT_NUMBERS).unwrap();
    let a = &p.ambient;
    assert_eq!(a.fade_seconds, 3.0);
    assert_eq!(a.leave_seconds(), crate::project::FASTEST_LEAVE);
    assert_eq!(a.after_seconds, 20.0);
    assert_eq!(a.sound_level, 0.8);
    assert_eq!(a.part_cross_minutes, 5.0);
    let presence = &a.presence;
    assert_eq!(presence.motion_threshold, 0.06);
    let fresh = crate::presence::PresenceConfig::default();
    assert_eq!(presence.stay_threshold, fresh.stay_threshold);
    assert_eq!(presence.rest_level, fresh.rest_level);
    let piece = &a.pieces[0];
    assert_eq!(piece.opacity, 1.0);
    let zone = piece.zone.unwrap();
    assert_eq!((zone.x, zone.y, zone.w, zone.h), (0.0, 0.0, 1.0, 1.0));
    assert_eq!(
        (p.cues[0].fade_seconds, p.cues[0].follow_seconds),
        (0.0, None)
    );
    assert_eq!(p.cues[1].fade_seconds, 0.0);
    assert_eq!(p.soundtrack.crossfade, 0.0);
    assert_eq!(p.soundtrack.length, None);
    assert_eq!(p.soundtrack.tracks[0].seconds, 0.0);
    for needle in [
        "motion_threshold",
        "stay_threshold",
        "rest_level",
        "ambient scene's fade",
        "ambient scene's wait",
        "ambient scene's volume",
        "day-part crossfade",
        "Ambient piece clock's opacity",
        "Ambient piece clock's zone",
        "Cue a's fade",
        "Cue a's follow time",
        "Cue b's fade",
        "music's crossfade",
        "music's length",
        "length of song.mp3",
    ] {
        assert!(
            said.iter().any(|s| s.contains(needle)),
            "{needle}: {said:?}"
        );
    }
    assert_eq!(said.len(), 15, "{said:?}");
    assert!(
        said.iter().all(|s| !s.contains("NaN in the file, outside")),
        "{said:?}"
    );
    // What opening put right is saved as numbers and opens again with nothing to say.
    let (again, said) = Project::from_toml_repaired(&p.to_toml().unwrap()).unwrap();
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(again, p);
}

#[test]
fn a_show_opened_with_nan_and_inf_runs_its_cues_and_room_without_ending_lumap() {
    let mut p = Project::from_toml(NOT_NUMBERS).unwrap();
    let mut runner = crate::cues::CueRunner::default();
    let cues = p.cues.clone();
    runner.go(&p, &cues[0], 0, 0.0);
    for patch in runner.tick(0.5) {
        let _ = p.apply_patch(&patch);
    }
    assert_eq!(runner.fade.as_ref().map_or(1.0, |f| f.progress(0.5)), 1.0);
    assert_eq!(crate::cues::run_seconds(&p.cues), None);
    assert!(p.soundtrack.seconds().is_finite());
    let mut flow = crate::presence::PresenceFlow::default();
    for k in 0..20 {
        let out = flow.tick(f64::from(k), 0.0, None, &p.ambient.presence);
        assert!(out.shown_level().is_finite());
    }
}

#[test]
fn a_sound_file_is_left_exactly_as_it_was() {
    let demo = super::super::demo_project();
    let (back, said) = Project::from_toml_repaired(&demo.to_toml().unwrap()).unwrap();
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(back, demo);
}

#[test]
fn the_companion_and_its_paths_keep_going_on_numbers_that_are_not_numbers() {
    let nan = f32::NAN;
    let map = SafeMap::build(&CompanionConfig::default(), &[], None, None);
    assert!(!map.safe_spots([nan, 0.2], 6).is_empty());
    let (at, _, _) = map.resolve_pin([0.5, 0.5], [nan, nan], None, &[("frame", [0.5, 0.5], 0.3)]);
    assert!(at.iter().all(|v| v.is_finite()));
    let ledge = LedgePerch {
        x0: 0.2,
        x1: 0.8,
        y: 0.9,
        score: 1.0,
    };
    assert!(ledge.stand_center([nan, nan]).iter().all(|v| v.is_finite()));
    let path = plan_hop_path([0.1, 0.1], [0.9, 0.2], &[ledge], None, [nan, nan]);
    assert!(!path.is_empty());

    let p = super::super::demo_project();
    let out = p.outputs[0].id.clone();
    let face = p.with_companion(&out, [nan, nan], [nan, nan]);
    let tilted = p.with_companion_aspect(&out, [nan, 0.5], nan, 1.0);
    let bubble = face.with_companion_bubble(&out, [nan, nan, nan, nan]);
    for copy in [&face, &tilted, &bubble] {
        let pts = copy.surfaces.last().unwrap().warp.points();
        assert!(pts.iter().all(|v| v.is_finite()), "{pts:?}");
    }
}

#[test]
fn the_display_copy_with_the_companion_keeps_night_mode() {
    let mut p = super::super::demo_project();
    p.night_mode.enabled = true;
    p.night_mode.warmth = 0.6;
    let out = p.outputs[0].id.clone();
    let face = p.with_companion(&out, [0.5, 0.5], [0.24, 0.24]);
    assert_eq!(face.night_mode, p.night_mode);
    let bubble = face.with_companion_bubble(&out, [0.2, 0.1, 0.6, 0.2]);
    assert_eq!(bubble.night_mode, p.night_mode);
}

#[test]
fn a_crop_from_a_file_past_its_edge_takes_a_live_width_without_ending_lumap() {
    let mut p = super::super::demo_project();
    let id = p.surfaces[0].id.clone();
    p.surfaces[0].crop.x = 0.995;
    p.surfaces[0].crop.y = f64::NAN;
    for (axis, v) in [("w", 0.5), ("h", 0.5)] {
        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse(&format!("/surface/{id}/crop/{axis}")).unwrap(),
            value: ParamValue::Number(v),
        })
        .unwrap();
    }
    let c = p.surfaces[0].crop;
    assert!(c.w.is_finite() && c.h.is_finite(), "{c:?}");
}

/// A show saved before the made prefix was kept for made things: a picture dropped in as
/// `show-intro.png`, its surface, and a cue of yours named under the prefix.
const OWN_UNDER_PREFIX: &str = r#"
schema_version = 2
name = "mine"

[[outputs]]
id = "o"
width = 1280
height = 720

[[sources]]
id = "show-intro"
kind = "image"
path = "show-intro.png"

[[sources]]
id = "red"
kind = "solid"
color = [1.0, 0.0, 0.0, 1.0]

[[surfaces]]
id = "show-intro-surface"
output = "o"
source = "show-intro"

[[surfaces]]
id = "wall"
output = "o"
source = "red"
z = 1

[[cues]]
id = "show-start"
name = "Start"
[cues.values]
"/surface/show-intro-surface/opacity" = 1.0
"#;

#[test]
fn make_the_show_and_clear_leave_your_own_things_under_the_made_prefix() {
    let (mut p, said) = Project::from_toml_repaired(OWN_UNDER_PREFIX).unwrap();
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[0].contains("my-show-intro-surface"), "{said:?}");
    autoshow::build(&mut p, 60.0, None).unwrap();
    assert!(p.cues.iter().any(|c| autoshow::is_made(&c.id)));
    // A made show saved and opened again is still all made: nothing of it is renamed.
    let (reopened, said) = Project::from_toml_repaired(&p.to_toml().unwrap()).unwrap();
    assert!(said.is_empty(), "{said:?}");
    let ids = |p: &Project| -> Vec<String> {
        let surfaces = p.surfaces.iter().map(|s| s.id.clone());
        let sources = p.sources.iter().map(|s| s.id.clone());
        surfaces
            .chain(sources)
            .chain(p.cues.iter().map(|c| c.id.clone()))
            .collect()
    };
    assert_eq!(ids(&reopened), ids(&p));
    let gone = autoshow::clear(&mut p);
    assert!(gone > 0);
    let surface = p.surface("my-show-intro-surface").unwrap();
    assert_eq!(surface.source, "my-show-intro");
    assert!(p.source("my-show-intro").is_some());
    assert!(p.surface("wall").is_some());
    let cue = p.cues.iter().find(|c| c.id == "my-show-start").unwrap();
    assert!(cue
        .values
        .contains_key("/surface/my-show-intro-surface/opacity"));
    assert!(!p.surfaces.iter().any(|s| autoshow::is_made(&s.id)));
}

#[test]
fn a_taken_own_name_gets_a_number() {
    let text = OWN_UNDER_PREFIX.replace(
        "[[surfaces]]\nid = \"wall\"",
        "[[surfaces]]\nid = \"my-show-intro-surface\"",
    );
    let (p, _) = Project::from_toml_repaired(&text).unwrap();
    assert!(p.surface("my-show-intro-surface-2").is_some());
    let cues = OWN_UNDER_PREFIX.replace(
        "[[cues]]\nid = \"show-start\"",
        "[[cues]]\nid = \"my-show-start\"\n[[cues]]\nid = \"show-start\"",
    );
    let (p, _) = Project::from_toml_repaired(&cues).unwrap();
    assert!(p.cues.iter().any(|c| c.id == "my-show-start-2"));
}

#[test]
fn new_ids_and_renames_never_take_the_made_prefix() {
    let mut p = super::super::demo_project();
    assert_eq!(p.fresh_id("show-intro"), "my-show-intro");
    let id = p.surfaces[0].id.clone();
    assert!(p.rewrite_id(IdKind::Surface, &id, "show-mine").is_err());
    assert!(p.rewrite_id(IdKind::Surface, &id, "mine").is_ok());
    assert_eq!(autoshow::own_id("wall"), "wall");
}

#[test]
fn renaming_your_own_things_carries_the_followers_pins_and_path_light_with_them() {
    use crate::follower::{FollowerSlot, ZoneOverride};
    use crate::memory_pins::SpatialMemoryPin;
    use crate::rules::{Rule, RuleAction, RuleTrigger};
    // The file as it was saved, read without opening's repair, so its old names stay.
    let mut raw: toml::Table = toml::from_str(OWN_UNDER_PREFIX).unwrap();
    super::super::migrate(&mut raw).unwrap();
    let mut held: Project = raw.try_into().unwrap();
    let wall = "show-intro-surface".to_string();
    held.followers.slots.push(FollowerSlot {
        id: "primary".into(),
        source: "show-intro".into(),
        surfaces: vec![wall.clone(), "wall".into()],
        pinned_surface: Some(wall.clone()),
        ..FollowerSlot::default()
    });
    held.followers.zone_overrides.push(ZoneOverride {
        zone_id: "desk".into(),
        pin_followers: [("primary".to_string(), wall.clone())].into(),
        activate_surfaces: vec![wall.clone()],
    });
    held.memory_pins.pins.push(SpatialMemoryPin {
        id: "note".into(),
        surface_id: wall.clone(),
        text: "Water the plants".into(),
        ..SpatialMemoryPin::default()
    });
    held.rules.push(Rule {
        id: "night".into(),
        name: "Night".into(),
        enabled: true,
        trigger: RuleTrigger::CueGo { cue: "x".into() },
        conditions: Vec::new(),
        run_during_show: false,
        actions: vec![RuleAction::PathLight {
            duration_secs: 60.0,
            max_luminance: 0.1,
            warmth: 0.9,
            surfaces: vec![wall.clone()],
        }],
        cooldown_seconds: 0.0,
    });
    let saved = held.to_toml().unwrap();
    assert!(saved.contains("show-intro-surface"), "{saved}");

    let (p, said) = Project::from_toml_repaired(&saved).unwrap();
    assert!(
        said.iter().any(|s| s.contains("my-show-intro-surface")),
        "{said:?}"
    );
    let new_wall = "my-show-intro-surface";
    let slot = &p.followers.slots[0];
    assert_eq!(slot.source, "my-show-intro");
    assert_eq!(slot.surfaces, vec![new_wall.to_string(), "wall".into()]);
    assert_eq!(slot.pinned_surface.as_deref(), Some(new_wall));
    let zone = &p.followers.zone_overrides[0];
    assert_eq!(zone.pin_followers["primary"], new_wall);
    assert_eq!(zone.activate_surfaces, vec![new_wall.to_string()]);
    assert_eq!(p.memory_pins.pins[0].surface_id, new_wall);
    let RuleAction::PathLight { surfaces, .. } = &p.rules[0].actions[0] else {
        panic!("{:?}", p.rules[0].actions);
    };
    assert_eq!(surfaces, &vec![new_wall.to_string()]);
    // Nothing anywhere still names the old wall or picture.
    let after = p.to_toml().unwrap();
    for old in ["\"show-intro\"", "\"show-intro-surface\""] {
        assert!(!after.contains(old), "{old}: {after}");
    }
}

#[test]
fn a_manual_rename_moves_follower_and_pin_references_and_their_zone() {
    use crate::follower::{FollowerSlot, ZoneOverride};
    use crate::geom::Vec2;
    use crate::memory_pins::SpatialMemoryPin;
    let mut p = super::super::demo_project();
    let wall = p.surfaces[0].id.clone();
    let source = p.surfaces[0].source.clone();
    p.camera.zones.push(crate::project::Zone::rect(
        "desk",
        Vec2::new(0.1, 0.1),
        Vec2::new(0.4, 0.4),
    ));
    p.followers.slots.push(FollowerSlot {
        id: "primary".into(),
        source: source.clone(),
        surfaces: vec![wall.clone()],
        pinned_surface: Some(wall.clone()),
        ..FollowerSlot::default()
    });
    p.followers.zone_overrides.push(ZoneOverride {
        zone_id: "desk".into(),
        pin_followers: [("primary".to_string(), wall.clone())].into(),
        activate_surfaces: vec![wall.clone()],
    });
    p.memory_pins.pins.push(SpatialMemoryPin {
        id: "note".into(),
        surface_id: wall.clone(),
        zone: Some("desk".into()),
        ..SpatialMemoryPin::default()
    });
    p.rewrite_id(IdKind::Surface, &wall, "renamed-wall")
        .unwrap();
    p.rewrite_id(IdKind::Source, &source, "renamed-source")
        .unwrap();
    p.rewrite_id(IdKind::Zone, "desk", "study").unwrap();
    let slot = &p.followers.slots[0];
    assert_eq!(slot.source, "renamed-source");
    assert_eq!(slot.surfaces, vec!["renamed-wall".to_string()]);
    assert_eq!(slot.pinned_surface.as_deref(), Some("renamed-wall"));
    let zone = &p.followers.zone_overrides[0];
    assert_eq!(zone.zone_id, "study");
    assert_eq!(zone.pin_followers["primary"], "renamed-wall");
    assert_eq!(zone.activate_surfaces, vec!["renamed-wall".to_string()]);
    let pin = &p.memory_pins.pins[0];
    assert_eq!(pin.surface_id, "renamed-wall");
    assert_eq!(pin.zone.as_deref(), Some("study"));
}

#[test]
fn a_second_thing_named_show_is_numbered_out_of_the_made_prefix() {
    let mut p = super::super::demo_project();
    let first = p.fresh_id("show");
    assert_eq!(first, "show");
    let mut taken = p.sources[0].clone();
    taken.id = first;
    p.sources.push(taken);
    let second = p.fresh_id("show");
    assert!(!autoshow::is_made(&second), "{second}");
    assert_eq!(second, "my-show-2");
}

#[test]
fn a_made_cue_past_999_is_still_made_and_keeps_its_name() {
    let text = OWN_UNDER_PREFIX.replace(
        "[[cues]]\nid = \"show-start\"",
        "[[cues]]\nid = \"show-1000-end\"\nname = \"End\"\n[[cues]]\nid = \"show-start\"",
    );
    let (p, said) = Project::from_toml_repaired(&text).unwrap();
    assert!(p.cues.iter().any(|c| c.id == "show-1000-end"), "{said:?}");
    assert!(
        !said.iter().any(|s| s.contains("show-1000-end")),
        "{said:?}"
    );
    // Fewer than three digits is not how a made cue is numbered: it is yours.
    let text = OWN_UNDER_PREFIX.replace("id = \"show-start\"", "id = \"show-12-start\"");
    let (p, _) = Project::from_toml_repaired(&text).unwrap();
    assert!(p.cues.iter().any(|c| c.id == "my-show-12-start"));
}

#[test]
fn damaged_parts_of_a_song_are_left_out_and_good_ones_stay() {
    let song = |parts: &str| {
        format!(
            "schema_version = 2\nname = \"parts\"\n\n[[beatmap.songs]]\npath = \"song.mp3\"\n\
             bpm = 120.0\nbars = [0.0, 2.0]\nenergy = [0.5, 0.5]\nloudness = nan\n{parts}"
        )
    };
    let part = |from: &str, to: &str| {
        format!("[[beatmap.songs.parts]]\nfrom = {from}\nto = {to}\nkind = \"big\"\n")
    };
    let good = song(&(part("0.0", "2.0") + &part("2.0", "4.0")));
    let (p, said) = Project::from_toml_repaired(&good).unwrap();
    assert_eq!(p.beatmap.songs[0].parts.len(), 2);
    assert_eq!(p.beatmap.songs[0].loudness, None);
    assert!(said.is_empty(), "{said:?}");
    let bad = song(&(part("0.0", "2.0") + &part("nan", "4.0")));
    let (p, said) = Project::from_toml_repaired(&bad).unwrap();
    assert!(p.beatmap.songs[0].parts.is_empty());
    assert_eq!(p.beatmap.songs[0].bars, vec![0.0, 2.0], "the rest stays");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("parts of song.mp3"), "{said:?}");
}
