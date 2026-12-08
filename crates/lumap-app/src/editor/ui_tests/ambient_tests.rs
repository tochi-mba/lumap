use super::*;
use lumap_core::ambient::Phase;
use lumap_core::project::SourceKind;

#[test]
fn the_ambient_card_adds_pieces_shows_them_and_works_while_live() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "4 Show");
    assert!(h.query_by_label("Between shows").is_some());
    assert!(
        h.query_by_label("Empty").is_some(),
        "the pill of an empty scene"
    );
    assert!(h
        .query_by_label("Nothing in the ambient scene yet")
        .is_some());

    // The first choices are a clock on the first surface.
    click(&mut h, "Add to ambient");
    let p = h.state().editor.project.clone();
    assert_eq!(p.ambient.pieces.len(), 1);
    let piece = &p.ambient.pieces[0];
    assert_eq!(piece.surface, p.surfaces[0].id);
    assert!(matches!(
        p.source(&piece.source).unwrap().kind,
        SourceKind::Clock { .. }
    ));
    assert!(h.query_by_label("By hand").is_some());

    // Another surface, another piece: the first stays as it is.
    click(&mut h, "Ambient surface");
    click(&mut h, "logo");
    click(&mut h, "Ambient content");
    click(&mut h, "Clock with digits");
    click(&mut h, "Add to ambient");
    let now = h.state().editor.project.ambient.clone();
    assert_eq!(now.pieces.len(), 2);
    assert_eq!(&now.pieces[0], piece);
    assert_eq!(now.pieces[1].surface, "logo");

    // Shown by hand while editing, and sent away again.
    click(&mut h, "Show ambient now");
    for _ in 0..80 {
        h.run_steps(3);
        std::thread::sleep(std::time::Duration::from_millis(50));
        if h.state().editor.ambient.phase() == Phase::On {
            break;
        }
    }
    assert_eq!(h.state().editor.ambient.phase(), Phase::On);
    assert!(h.query_by_label("On").is_some());
    click(&mut h, "Send ambient away");
    assert!(!h.state().editor.ambient.asked_for());

    // Switched on, and changed while live.
    click(&mut h, "Show between shows");
    assert!(h.state().editor.project.ambient.enabled);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    let before = h.state().editor.project.ambient.pieces.len();
    let id = h.state().editor.project.ambient.pieces[1].id.clone();
    h.state_mut().editor.ambient_remove(&id);
    settle(&mut h);
    assert_eq!(h.state().editor.project.ambient.pieces.len(), before - 1);
    // A in show mode sends it away or brings it.
    let showing = h.state().editor.ambient.showing() || h.state().editor.ambient.asked_for();
    h.key_press(Key::A);
    settle(&mut h);
    let after = h.state().editor.ambient.asked_for();
    assert!(!(showing && after), "A toggled it");
}

#[test]
fn removing_a_piece_from_the_card_leaves_the_others() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "4 Show");
    click(&mut h, "Use what is on the wall");
    let pieces = h.state().editor.project.ambient.pieces.clone();
    assert!(pieces.len() >= 2);
    click(&mut h, &format!("Remove {}", pieces[0].id));
    assert_eq!(h.state().editor.project.ambient.pieces, pieces[1..]);
    // Undo brings it back: one step.
    h.state_mut().editor.undo();
    assert_eq!(h.state().editor.project.ambient.pieces, pieces);
}
