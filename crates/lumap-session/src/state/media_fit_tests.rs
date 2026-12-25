use super::*;
use lumap_core::geom::Vec2;
use lumap_core::project::{demo_project, FitMode};

/// The demo show with a photo on three surfaces.
fn photos() -> (Editor, [String; 3]) {
    let mut project = demo_project();
    let kind = SourceKind::Image {
        path: "face.png".into(),
    };
    project.sources.push(lumap_core::project::Source {
        id: "face".into(),
        kind,
    });
    let ids: Vec<String> = project.surfaces.iter().map(|s| s.id.clone()).collect();
    let mut third = project.surfaces[0].clone();
    third.id = "third".into();
    project.surfaces.push(third);
    let ids = [ids[0].clone(), ids[1].clone(), "third".to_string()];
    for s in &mut project.surfaces {
        if ids.contains(&s.id) {
            s.source = "face".into();
            s.source_quad = None;
            s.locked = false;
            s.fit = Fit::default();
        }
    }
    (Editor::new(project, None), ids)
}

fn fit(e: &Editor, id: &str) -> Fit {
    e.project.surface(id).unwrap().fit
}

#[test]
fn a_drag_of_the_point_is_one_step_and_a_show_refuses_it() {
    let (mut e, [a, ..]) = photos();
    let steps = e.history.undo_len();
    for x in [0.4, 0.3, 0.2] {
        let to = Fit {
            focus: Vec2::new(x, 0.3),
            ..Fit::of(FitMode::Fill)
        };
        assert!(e.set_fit(&a, to));
    }
    e.commit();
    assert_eq!(e.history.undo_len(), steps + 1);
    assert_eq!(fit(&e, &a).focus.x, 0.2);
    assert!(e.undo());
    assert_eq!(fit(&e, &a), Fit::default());

    assert!(!e.set_fit("nobody", Fit::default()));
    e.show_mode = true;
    assert!(!e.set_fit(&a, Fit::of(FitMode::Whole)));
    assert_eq!(fit(&e, &a), Fit::default());
}

#[test]
fn one_press_gives_every_photo_the_choice_and_leaves_each_its_own_point() {
    let (mut e, [a, b, c]) = photos();
    let mine = Fit {
        focus: Vec2::new(0.1, 0.9),
        ..Fit::of(FitMode::Fill)
    };
    let theirs = Vec2::new(0.8, 0.2);
    e.set_fit(&a, mine);
    e.set_fit(
        &b,
        Fit {
            focus: theirs,
            ..Fit::default()
        },
    );
    e.commit();
    let steps = e.history.undo_len();
    let other: Vec<_> = e
        .project
        .surfaces
        .iter()
        .filter(|s| s.source != "face")
        .cloned()
        .collect();
    assert_eq!(e.photos_fitted_otherwise(&a), [b.clone(), c.clone()]);
    assert_eq!(e.fit_photos_like(&a), 2);
    assert_eq!(e.history.undo_len(), steps + 1);
    assert_eq!(fit(&e, &b).mode, FitMode::Fill);
    assert_eq!(fit(&e, &b).focus, theirs);
    assert_eq!(fit(&e, &c).mode, FitMode::Fill);
    for s in &other {
        assert_eq!(e.project.surface(&s.id), Some(s), "what is no photo stays");
    }
    assert_eq!(e.fit_photos_like(&a), 0, "nothing left to do is no step");
    assert_eq!(e.history.undo_len(), steps + 1);
    assert!(e.undo());
    assert_eq!(fit(&e, &b).mode, FitMode::Stretch);
    assert_eq!(fit(&e, &c).mode, FitMode::Stretch);
}

#[test]
fn a_locked_photo_and_one_laid_across_surfaces_stay() {
    let (mut e, [a, b, c]) = photos();
    e.set_fit(&a, Fit::of(FitMode::Whole));
    e.commit();
    e.edit(|p| {
        p.surface_mut(&b).unwrap().locked = true;
        p.surface_mut(&c).unwrap().source_quad =
            Some([(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (0.0, 1.0)].map(|(x, y)| Vec2::new(x, y)));
    });
    assert!(e.photos_fitted_otherwise(&a).is_empty());
    assert_eq!(e.fit_photos_like(&a), 0);
}
