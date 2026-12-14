#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_core::ambient::zones::GAP;
use lumap_core::project::{demo_project, ClockFace, OWN_SOURCE};

fn editor() -> Editor {
    let mut p = demo_project();
    p.ambient.pieces.clear();
    Editor::new(p, None)
}

fn clock() -> SourceKind {
    SourceKind::Clock {
        face: ClockFace::Analog,
        seconds: true,
        hours24: true,
        color: [1.0; 4],
        glow: 0.0,
        wide: false,
    }
}

/// A clock over the whole left wall, called `back`.
fn with_back(e: &mut Editor) {
    e.ambient_put(put(
        "back".into(),
        "wall-left".into(),
        Content::Kind(clock()),
    ))
    .unwrap();
}

#[test]
fn the_room_has_one_switch_with_three_places() {
    for mode in RoomMode::ALL {
        assert!(mode.label().is_ascii() && mode.hint().is_ascii());
    }
    let mut e = editor();
    assert_eq!(e.room_mode(), RoomMode::Off);
    // Nothing to show: On Now says so and stays off.
    assert!(!e.set_room_mode(RoomMode::OnNow));
    assert!(e.status.contains("Add a piece first"), "{}", e.status);
    with_back(&mut e);
    assert!(e.set_room_mode(RoomMode::OnNow));
    assert_eq!(e.room_mode(), RoomMode::OnNow);
    assert!(e.ambient.asked_for());
    // Auto sends the scene shown by hand away and lets it come by itself.
    assert!(e.set_room_mode(RoomMode::Auto));
    assert_eq!(e.room_mode(), RoomMode::Auto);
    assert!(!e.ambient.asked_for() && e.project.ambient.enabled);
    assert!(e.set_room_mode(RoomMode::Off));
    assert_eq!(e.room_mode(), RoomMode::Off);
    assert!(!e.project.ambient.enabled);
    assert!(!e.set_room_mode(RoomMode::Off), "already off");
    // From on by hand straight to off.
    e.set_room_mode(RoomMode::OnNow);
    assert!(e.set_room_mode(RoomMode::Off));
    assert!(!e.ambient.asked_for() && !e.project.ambient.enabled);
}

#[test]
fn a_click_picks_the_piece_and_a_dropped_widget_makes_a_zone_clear_of_the_others() {
    let mut e = editor();
    with_back(&mut e);
    let centre = Vec2::new(0.5, 0.5);
    let first = e
        .ambient_drop("left", centre, Dropped::Widget(clock(), 1.0))
        .unwrap();
    assert_eq!(e.ambient_selected.as_deref(), Some(first.as_str()));
    let zone = e.project.ambient.piece(&first).unwrap().zone.unwrap();
    assert_eq!(
        e.project.ambient.piece(&first).unwrap().surface,
        "wall-left"
    );

    // A click on it picks it, not the clock behind it, and not the wall.
    e.ambient_selected = None;
    assert_eq!(
        e.ambient_pick("left", centre).as_deref(),
        Some(first.as_str())
    );
    assert_eq!(e.ambient_picked().unwrap().id, first);
    assert_eq!(
        e.ambient_pick("left", Vec2::new(0.1, 0.5)).as_deref(),
        Some("back")
    );
    assert_eq!(e.ambient_pick("left", Vec2::new(0.99, 0.99)), None);
    assert!(e.ambient_picked().is_none());

    // Dropped on the same spot, the next one finds its own room.
    let second = e
        .ambient_drop("left", centre, Dropped::Widget(clock(), 1.0))
        .unwrap();
    assert_ne!(second, first);
    let other = e.project.ambient.piece(&second).unwrap().zone.unwrap();
    assert!(!zone.overlaps(other, GAP - 1e-9), "{zone:?} {other:?}");

    // Off every surface it has nowhere to go; on a full surface there is no room.
    let off = e.ambient_drop("left", Vec2::new(0.99, 0.99), Dropped::Widget(clock(), 1.0));
    assert!(off.unwrap_err().contains("on a surface"));
    assert!(e.ambient_set_zone("back", Some(Zone::new(0.0, 0.0, 1.0, 1.0)), true));
    let full = e.ambient_drop("left", centre, Dropped::Widget(clock(), 1.0));
    assert!(full.unwrap_err().contains("no room left"));
    assert!(e.ambient_set_zone("back", None, true));
    assert!(e.project.ambient.piece("back").unwrap().zone.is_none());
}

#[test]
fn a_dropped_look_or_sound_goes_onto_the_piece_it_lands_on() {
    let mut e = editor();
    with_back(&mut e);
    let centre = Vec2::new(0.5, 0.5);
    let widget = e
        .ambient_drop("left", centre, Dropped::Widget(clock(), 1.0))
        .unwrap();
    let zone = e.project.ambient.piece(&widget).unwrap().zone;

    // A look on the widget replaces what it shows and keeps its place.
    let same = e
        .ambient_drop("left", centre, Dropped::Look("Starfield".into()))
        .unwrap();
    assert_eq!(same, widget);
    let piece = e.project.ambient.piece(&widget).unwrap();
    assert_eq!(piece.zone, zone);
    let shows = &e.project.source(&piece.source).unwrap().kind;
    assert!(!matches!(shows, SourceKind::Clock { .. }), "{shows:?}");

    // A look where there is no piece makes one of the whole surface.
    let n = e.project.ambient.pieces.len();
    let made = e
        .ambient_drop(
            "right",
            Vec2::new(0.3, 0.3),
            Dropped::Look("Candlelight".into()),
        )
        .unwrap();
    assert_eq!(e.project.ambient.pieces.len(), n + 1);
    let piece = e.project.ambient.piece(&made).unwrap();
    assert_eq!(piece.surface, "wall-right");
    assert!(piece.zone.is_none());

    // A sound goes onto the piece and is heard from it; nowhere it is refused.
    let heard = e
        .ambient_drop(
            "right",
            Vec2::new(0.3, 0.3),
            Dropped::Sound(Soundscape::Rain),
        )
        .unwrap();
    assert_eq!(heard, made);
    let sound = e
        .project
        .ambient
        .piece(&made)
        .unwrap()
        .sound
        .clone()
        .unwrap();
    assert_eq!(Soundscape::of(&sound.path), Some(Soundscape::Rain));
    let nowhere = e.ambient_drop(
        "left",
        Vec2::new(0.99, 0.99),
        Dropped::Sound(Soundscape::Rain),
    );
    assert!(nowhere.unwrap_err().contains("on a piece"));
    // Another sound keeps the first one's level.
    e.edit_ambient(|p| {
        p.ambient
            .pieces
            .iter_mut()
            .find(|p| p.id == made)
            .unwrap()
            .sound
            .as_mut()
            .unwrap()
            .level = 0.4;
    });
    e.ambient_drop(
        "right",
        Vec2::new(0.3, 0.3),
        Dropped::Sound(Soundscape::Hearth),
    )
    .unwrap();
    let sound = e
        .project
        .ambient
        .piece(&made)
        .unwrap()
        .sound
        .clone()
        .unwrap();
    assert_eq!(Soundscape::of(&sound.path), Some(Soundscape::Hearth));
    assert_eq!(sound.level, 0.4);
}

#[test]
fn pieces_and_their_layers_change_places_one_step_at_a_time() {
    let mut e = editor();
    for id in ["a", "b", "c"] {
        e.ambient_put(put(id.into(), "wall-left".into(), Content::Kind(clock())))
            .unwrap();
    }
    let order = |e: &Editor| -> Vec<String> {
        e.project
            .ambient
            .pieces
            .iter()
            .map(|p| p.id.clone())
            .collect()
    };
    let steps = e.history.undo_len();
    assert!(e.ambient_restack("c", -2));
    assert_eq!(order(&e), ["c", "a", "b"]);
    assert_eq!(e.history.undo_len(), steps + 1);
    assert!(!e.ambient_restack("c", -1), "already at the bottom");
    assert!(e.ambient_restack("c", 5));
    assert_eq!(order(&e), ["a", "b", "c"]);
    assert!(!e.ambient_restack("nobody", 1));

    let one = e.ambient_add_layer("a", "Starfield").unwrap();
    let two = e.ambient_add_layer("a", "Candlelight").unwrap();
    assert_eq!((one.as_str(), two.as_str()), ("layer-1", "layer-2"));
    let source = format!("{OWN_SOURCE}a-layer-1");
    assert!(e.project.source(&source).is_some());
    assert!(e.ambient_restack_layer("a", "layer-2", -1));
    let layers = |e: &Editor| -> Vec<String> {
        e.project
            .ambient
            .piece("a")
            .unwrap()
            .layers
            .iter()
            .map(|l| l.id.clone())
            .collect()
    };
    assert_eq!(layers(&e), ["layer-2", "layer-1"]);
    assert!(!e.ambient_restack_layer("a", "layer-2", -1));
    assert!(!e.ambient_restack_layer("a", "none", 1));
    assert!(!e.ambient_restack_layer("nobody", "layer-1", 1));
    assert!(e.ambient_remove_layer("a", "layer-1"));
    assert_eq!(layers(&e), ["layer-2"]);
    assert!(
        e.project.source(&source).is_none(),
        "its source went with it"
    );
    assert!(!e.ambient_remove_layer("a", "layer-1"));
    // A third layer takes a name no layer has.
    assert_eq!(e.ambient_add_layer("a", "Starfield").unwrap(), "layer-3");
    assert!(e.ambient_add_layer("a", "No such look").is_err());
    assert!(e.ambient_add_layer("nobody", "Starfield").is_err());
}
