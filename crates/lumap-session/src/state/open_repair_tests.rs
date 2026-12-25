//! Opening a damaged show file, a show holding your own `show-` ids, and Night mode with the
//! companion on the wall: each through the editor, the way the app does it.

use super::{AlignOp, Editor};
use lumap_core::autoshow;
use lumap_core::project::demo_project;
use std::time::Instant;

/// A show damaged by hand: the companion's size is not a number (every frame of the companion
/// used to end lumap on it) and a mesh holds two points where its size needs sixteen.
const DAMAGED: &str = r#"
schema_version = 2
name = "damaged"
master = nan

[[outputs]]
id = "o"
width = 1280
height = 720

[[outputs]]
id = "p"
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

[[surfaces]]
id = "mesh"
output = "p"
source = "red"

[surfaces.warp]
kind = "bezier"
cols = 1
rows = 1
control_points = [{ x = 0.0, y = 0.0 }, { x = 1.0, y = 0.0 }]

[companion]
enabled = true
projector = "o"
screen_size = [nan, 0.2]
"#;

fn open(text: &str) -> (tempfile::TempDir, Editor) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("show.lumap.toml");
    std::fs::write(&path, text).unwrap();
    let editor = Editor::open(&path).unwrap();
    (dir, editor)
}

#[test]
fn a_damaged_show_opens_runs_a_companion_frame_and_flips_its_broken_mesh() {
    let (_dir, mut e) = open(DAMAGED);
    assert_eq!(e.project.companion.screen_size, [0.24, 0.2]);
    assert_eq!(e.project.master, 1.0);
    assert!(
        e.status.contains("companion's screen width"),
        "{}",
        e.status
    );
    assert!(e.status.contains("brightness"), "{}", e.status);
    // One frame of the companion: the safe map and its spots, then the wall's scene.
    e.tick_companion(Instant::now(), 0.0, None);
    e.rebuild_companion_safe_map();
    assert!(e.companion.screen_size.iter().all(|v| v.is_finite()));
    assert!(crate::helpers::scene_for_companion(&mut e, "o", true).is_some());
    // Flipping the surface whose mesh does not fit its size leaves it as it was.
    e.align("mesh", AlignOp::FlipHorizontal);
    e.align("mesh", AlignOp::FlipVertical);
    assert_eq!(e.project.surface("mesh").unwrap().warp.points().len(), 2);
}

/// A show saved before the made prefix was kept for made things: a picture dropped in as
/// `show-intro.png` and its surface, beside a surface of yours under no prefix.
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
"#;

#[test]
fn make_the_show_then_clear_keeps_your_own_show_named_picture() {
    let (_dir, mut e) = open(OWN_UNDER_PREFIX);
    assert!(e.status.contains("my-show-intro-surface"), "{}", e.status);
    e.make_show(60.0);
    assert!(e.has_made_show(), "{}", e.status);
    assert!(e.clear_show());
    let picture = |e: &Editor| {
        e.project.surfaces.iter().any(|s| {
            matches!(
                e.project.source(&s.source).map(|x| &x.kind),
                Some(lumap_core::project::SourceKind::Image { .. })
            )
        })
    };
    assert!(picture(&e), "{:?}", e.project.surfaces);
    assert!(e.project.source("my-show-intro").is_some());
    assert!(e.project.surface("wall").is_some());
    assert!(!e.project.surfaces.iter().any(|s| autoshow::is_made(&s.id)));
}

#[test]
fn night_mode_reaches_the_wall_with_the_companion_on_it() {
    let mut e = Editor::new(demo_project(), None);
    let output = e.project.outputs[0].id.clone();
    let day = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
    e.project.night_mode.enabled = true;
    e.project.companion.enabled = true;
    e.sync_companion_source();
    e.tick_companion(Instant::now(), 0.0, None);
    assert!(e.companion_active_on(&output));
    let night = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
    assert_ne!(
        night.post, day.post,
        "Night mode changes nothing on its own"
    );
    let with_companion = crate::helpers::scene_for_companion(&mut e, &output, true).unwrap();
    assert_eq!(with_companion.post, night.post);
}

/// A show with three things to say on opening: a projector named like a Windows device, a
/// brightness that is not a number, and an inbound webhook saved with no secret.
const THREE_MESSAGES: &str = r#"
schema_version = 2
name = "three"
master = nan

[[outputs]]
id = "CON"
width = 1280
height = 720

[[sources]]
id = "red"
kind = "solid"
color = [1.0, 0.0, 0.0, 1.0]

[[surfaces]]
id = "s"
output = "CON"
source = "red"

[[smart_home.inbound_hooks]]
id = "doorbell"
name = "Doorbell"
"#;

#[test]
fn every_message_of_opening_is_kept_and_none_replaces_another() {
    let (_dir, e) = open(THREE_MESSAGES);
    for needle in [
        "The projector named \"CON\" has no scan folder",
        "brightness",
        "The inbound webhook doorbell has no secret",
    ] {
        assert!(e.status.contains(needle), "{needle}: {}", e.status);
    }
    // Said once, not once per look at the file.
    assert_eq!(e.status.matches("has no secret").count(), 1, "{}", e.status);
}

/// A show someone sent, whose film is a web address and whose photo is on a network share.
const FAR_AWAY: &str = r#"
schema_version = 2
name = "sent"

[[outputs]]
id = "o"
width = 1280
height = 720

[[sources]]
id = "film"
kind = "video"
path = "http://example.invalid/film.mp4"

[[sources]]
id = "photo"
kind = "image"
path = '\\host\share\photo.png'

[[surfaces]]
id = "wall"
output = "o"
source = "film"

[[surfaces]]
id = "door"
output = "o"
source = "photo"
z = 1
"#;

#[test]
fn a_sent_show_naming_a_web_address_and_a_share_opens_and_says_which_it_refused() {
    let (dir, e) = open(FAR_AWAY);
    assert!(e.base_dir().is_absolute());
    assert_eq!(
        std::fs::canonicalize(e.base_dir()).unwrap(),
        std::fs::canonicalize(dir.path()).unwrap()
    );
    let said = &e.status;
    assert!(
        said.starts_with("2 pieces of content failed to open."),
        "{said}"
    );
    assert!(
        said.contains(
            "The show asks \"film\" to play \"http://example.invalid/film.mp4\", which is a web \
             address, not a file on this computer, so lumap did not open it."
        ),
        "{said}"
    );
    assert!(said.contains("The show asks \"photo\""), "{said}");
    assert!(
        said.contains("a network share, not a file on this computer"),
        "{said}"
    );
}
