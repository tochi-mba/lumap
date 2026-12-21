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
go_guard = -3.0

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
    assert_eq!(p.go_guard, 0.0);
    let s = &p.surfaces[0];
    assert_eq!((s.opacity, s.level), (1.0, 1.0));
    assert_eq!(s.crop, Crop::default());
    assert_eq!(p.companion.screen_size, [0.24, 0.2]);
    assert_eq!(p.companion.home, [0.5, 0.5]);
    assert_eq!(p.companion.move_speed, 1.6);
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
    assert_eq!(said.len(), 14, "{said:?}");
    // `from_toml` repairs the same way; a repaired project needs nothing more.
    let mut again = Project::from_toml(DAMAGED).unwrap();
    assert_eq!(again.companion.screen_size, [0.24, 0.2]);
    assert!(again.repair().is_empty());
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
