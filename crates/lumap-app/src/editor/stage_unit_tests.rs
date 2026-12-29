use super::*;

#[test]
fn fit_scales_the_union_into_the_area() {
    let avail = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 500.0));
    let a = desktop_rect(0, 0, 1920, 1080);
    let b = desktop_rect(1920, 0, 1920, 1080);
    let (origin, scale) = fit(avail, &[a, b]);
    let sa = to_screen(origin, scale, a);
    let sb = to_screen(origin, scale, b);
    assert!(
        (sa.width() + sb.width() - 952.0).abs() < 0.5,
        "fills the width minus margins"
    );
    assert!(sa.max.x <= sb.min.x + 0.01);
    assert!(avail.contains_rect(sa) && avail.contains_rect(sb));
    assert_eq!(fit(avail, &[]), (avail.min, 1.0));
    assert_eq!(fit(avail, &[Rect::NOTHING]), (avail.min, 1.0));
}

#[test]
fn an_overlap_is_labelled_with_its_size_in_pixels() {
    let left = desktop_rect(0, 0, 1920, 1080);
    let right = desktop_rect(1536, 0, 1920, 1080);
    assert_eq!(overlap_label(left.intersect(right)), "Overlap 384x1080 px");
    let below = desktop_rect(0, 900, 1920, 1080);
    assert_eq!(overlap_label(left.intersect(below)), "Overlap 1920x180 px");
}

#[test]
fn hints_name_the_projector_that_will_land_on_the_display() {
    assert_eq!(
        assign_hint(Some(("left", false))),
        "Click to put projector \"left\" here"
    );
    // One that is on a display already moves.
    assert_eq!(
        assign_hint(Some(("left", true))),
        "Click to move projector \"left\" here"
    );
    assert_eq!(assign_hint(None), "Add a projector to use this display");
    assert_eq!(
        drop_hint("output-2", true),
        "Drop to put projector \"output-2\" here"
    );
    assert_eq!(
        drop_hint("output-2", false),
        "Drop projector \"output-2\" on a display"
    );
}

#[test]
fn a_display_says_what_it_shows_or_what_a_click_would_put_there() {
    assert_eq!(
        display_words(&[], Some(("left", false))),
        "Click to put projector \"left\" here"
    );
    assert_eq!(
        display_words(&[], None),
        "Add a projector to use this display"
    );
    assert_eq!(
        display_words(&["left"], Some(("right", false))),
        "Shows projector \"left\""
    );
    assert_eq!(
        display_words(&["left", "right"], None),
        "Shows projector \"left\", \"right\""
    );
}

#[test]
fn trouble_mark_label_names_surface_and_reason() {
    assert_eq!(
        trouble_mark_label("Door", "its film is missing."),
        "Door: its film is missing"
    );
    assert_eq!(
        trouble_mark_label("logo", "the file poster.png is missing"),
        "logo: the file poster.png is missing"
    );
}

#[test]
#[allow(clippy::unwrap_used)]
fn missing_content_mark_shows_and_relinks_in_every_view() {
    use super::super::canvas::{show as show_canvas, CanvasView};
    use super::super::panels::Actions;
    use egui_kittest::kittest::{NodeT, Queryable};
    use lumap_core::project::{demo_project, Placement, Source, SourceKind};
    let fmt = wgpu::TextureFormat::Bgra8Unorm;
    for view in [
        CanvasView::Projector,
        CanvasView::WholeRoom,
        CanvasView::Stage,
    ] {
        let mut project = demo_project();
        project.outputs[1].placement = Some(Placement {
            monitor: "DISPLAY1".into(),
            x: 0,
            y: 0,
        });
        project.sources.push(Source {
            id: "poster".into(),
            kind: SourceKind::Image {
                path: "no-such-folder/poster.png".into(),
            },
        });
        project.surface_mut("logo").unwrap().source = "poster".into();
        let mut ed = Editor::new(project, None);
        ed.sources.sync(&ed.project);
        for _ in 0..100 {
            if ed.trouble_with("poster").is_some() {
                break;
            }
            ed.poll_sources(false);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        ed.scans
            .put(lumap_session::scan::map_room::scan_of("right", &[]));
        assert!(ed.trouble_with("poster").is_some());
        let mons = vec![MonitorInfo {
            name: "DISPLAY1".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
        }];
        let st = CanvasState {
            view,
            output: Some("right".into()),
            ..CanvasState::default()
        };
        let mut h = egui_kittest::Harness::builder()
            .with_size(Vec2::new(1200.0, 720.0))
            .build_ui_state(
                move |ui, (ed, st, act): &mut (Editor, CanvasState, Actions)| {
                    if st.is_stage() {
                        show(ui, ed, st, &mons, Some("DISPLAY1"), fmt, act);
                    } else {
                        show_canvas(ui, ed, st, fmt, act);
                    }
                },
                (ed, st, Actions::default()),
            );
        h.run_steps(3);
        let node = h.get_by_label_contains("logo: ");
        assert!(node.rect().width() >= 40.0 && node.rect().height() >= 18.0);
        node.click();
        h.run_steps(2);
        let (ed, _, act) = h.state();
        assert_eq!(
            act.relink_source.as_deref(),
            Some("poster"),
            "view {view:?}"
        );
        assert_eq!(
            ed.selection,
            Selection::Surface {
                id: "logo".into(),
                mask: None
            }
        );
    }
}
