#![allow(clippy::unwrap_used)]
use super::*;
use lumap_core::project::{demo_project, Source, SourceKind, WidgetConfig, WidgetKind};

/// A show with a quote on `wall-left`, or on no surface at all.
fn show(placed: bool) -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.edit(|p| {
        p.sources.push(Source {
            id: "quote".into(),
            kind: SourceKind::Widget(WidgetConfig::preset(WidgetKind::QuoteOfDay)),
        });
        if placed {
            p.surface_mut("wall-left").unwrap().source = "quote".into();
        }
    });
    e
}

fn scanned(mut e: Editor) -> Editor {
    let folder = std::env::temp_dir().join("lumap-text-places-editor");
    e.scans.put(crate::scan::beam_wall(folder, 0, None));
    e
}

#[test]
fn with_no_scan_the_places_say_what_to_do() {
    let found = show(true).text_places("quote", 36);
    assert!(found.places.is_empty());
    assert!(found.why_none.unwrap().contains("Scan the room"));
}

#[test]
fn putting_text_on_a_place_is_one_undo_step_and_in_front() {
    let mut e = scanned(show(true));
    let found = e.text_places("quote", 36);
    assert_eq!(found.why_none, None);
    assert!(!found.places.is_empty() && found.places.len() <= MOST_PLACES);
    let place = &found.places[0];
    assert_ne!(place.surface.as_deref(), Some("wall-left"));
    let before = e.project.surfaces.clone();
    assert!(e.put_text_at("quote", place));
    let s = e.project.surface("wall-left").unwrap();
    assert_eq!(s.warp.outer_corners(), place.corners);
    assert_eq!(s.output, "left");
    let front = e.project.surfaces.iter().filter(|o| o.output == "left");
    assert_eq!(front.map(|o| o.z).max(), Some(s.z));
    assert!(e.status.contains(&place.name), "{}", e.status);
    assert!(e.undo());
    assert_eq!(e.project.surfaces, before);
}

#[test]
fn text_on_no_surface_gets_one_and_a_locked_one_stays() {
    let mut e = scanned(show(false));
    let place = e.text_places("quote", 36).places[0].clone();
    let count = e.project.surfaces.len();
    assert!(e.put_text_at("quote", &place));
    assert_eq!(e.project.surfaces.len(), count + 1);
    let new = e.project.surfaces.iter().find(|s| s.source == "quote");
    assert_eq!(new.unwrap().warp.outer_corners(), place.corners);
    assert!(e.undo());
    assert_eq!(e.project.surfaces.len(), count);

    let mut e = scanned(show(true));
    e.edit(|p| p.surface_mut("wall-left").unwrap().locked = true);
    let before = e.project.surfaces.clone();
    assert!(!e.put_text_at("quote", &place));
    assert!(e.status.contains("locked"), "{}", e.status);
    assert_eq!(e.project.surfaces, before);
}
