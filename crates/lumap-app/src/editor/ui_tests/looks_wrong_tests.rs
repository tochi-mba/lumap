//! Headless UI tests and visual sheet capture for "It looks wrong".

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::editor::panels::looks_wrong::Symptom;
use crate::editor::state::PlacedReport;
use lumap_core::project::{Placement, SourceKind};

fn open_demo() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.project.output_mut("left").unwrap().placement = Some(Placement {
        monitor: "DISPLAY2".into(),
        x: 1920,
        y: 0,
    });
    e.open_outputs = vec!["left".into()];
    e
}

#[test]
fn it_looks_wrong_catches_master_zero_and_turns_it_up() {
    let _settings = settings_guard();
    let mut e = open_demo();
    e.project.master = 0.0;
    let mut h = harness(e);
    workspace(&mut h, "Design");
    assert!(h.query_by_label("It looks wrong").is_some());

    click(&mut h, "It looks wrong");
    assert!(h.state().panels.looks_wrong.open);
    assert!(h
        .query_by_label("Master is at 0, so nothing reaches the wall.")
        .is_some());

    // `wall_line` and the "It looks wrong" window both offer "Turn up Master"; click the
    // window's primary button (the last one in tree order).
    let buttons: Vec<_> = h.query_all_by_label("Turn up Master").collect();
    assert!(!buttons.is_empty());
    buttons.last().unwrap().click();
    settle(&mut h);
    assert_eq!(h.state().editor.project.master, 1.0);
}

#[test]
fn it_looks_wrong_catches_missing_film_and_unloaded_scan() {
    let _settings = settings_guard();
    let mut e = open_demo();
    let sid = e.project.surfaces[0].id.clone();
    let vid = e.add_source(SourceKind::Video {
        path: "missing-film.mp4".into(),
        playback: lumap_core::project::Playback::default(),
    });
    e.project.surface_mut(&sid).unwrap().source = vid;
    let mut h = harness(e);
    workspace(&mut h, "Design");
    click(&mut h, "It looks wrong");
    assert!(h.query_by_label("Find missing file...").is_some());

    // Clear missing file and inject an unloaded/missing scan instead.
    let mut e2 = open_demo();
    e2.project.output_mut("left").unwrap().scan = Some("missing.scan/left".into());
    let mut h2 = harness(e2);
    workspace(&mut h2, "Design");
    click(&mut h2, "It looks wrong");
    assert!(h2.query_by_label("Scan again").is_some());
}

#[test]
fn it_looks_wrong_moved_projector_shows_six_drawings_and_steps_with_did_not_help() {
    let _settings = settings_guard();
    let mut e = open_demo();
    let scan = crate::editor::wall::tests::leaning_scan("left");
    e.project.output_mut("left").unwrap().scan = Some(scan.folder.to_string_lossy().into_owned());
    e.scans.put(scan);
    let mut h = harness(e);
    h.state_mut().live.placed_reports = vec![PlacedReport {
        projector: "left".into(),
        moved: Some(true),
        say: "left has moved since its scan.".into(),
    }];
    workspace(&mut h, "Design");
    click(&mut h, "It looks wrong");

    // No camera-free issue -> all six small drawings are shown.
    for sym in Symptom::ALL {
        assert!(
            h.query_by_label(sym.label()).is_some(),
            "missing drawing card {}",
            sym.label()
        );
    }

    click(&mut h, "Slid off");
    assert!(h.query_by_label("left has moved since its scan.").is_some());
    assert!(h.query_by_label("Re-align").is_some());

    click(&mut h, "That did not help");
    assert!(h.query_by_label("Check position").is_some());

    click(&mut h, "That did not help");
    assert!(h.query_by_label("Check projector drift").is_some());

    click(&mut h, "That did not help");
    assert!(h
        .query_by_label("Measure each surface's outline against the real wall edges.")
        .is_some());
    assert!(
        h.query_all_by_label("Check alignment of all surfaces")
            .count()
            >= 1
    );
}

#[test]
fn realign_in_it_looks_wrong_asks_for_the_two_photo_put_back_not_a_scan() {
    let _settings = settings_guard();
    let mut e = open_demo();
    let scan = crate::editor::wall::tests::leaning_scan("left");
    e.project.output_mut("left").unwrap().scan = Some(scan.folder.to_string_lossy().into_owned());
    e.scans.put(scan);
    let mut h = harness(e);
    h.state_mut().live.placed_reports = vec![PlacedReport {
        projector: "left".into(),
        moved: Some(true),
        say: "left has moved since its scan.".into(),
    }];
    workspace(&mut h, "Design");
    click(&mut h, "It looks wrong");
    click(&mut h, "Slid off");
    click(&mut h, "Re-align");

    let app = h.state();
    assert!(app.panels.looks_wrong.open, "the answer comes in it");
    assert!(app.scan.is_none(), "no scan before the two photos");
    let said = app.live.put_back.said.clone().unwrap_or_default();
    assert!(
        app.live.put_back.busy() || said.contains("left"),
        "{said:?} {}",
        app.editor.status
    );
}

#[test]
#[ignore = "renders visual sheet into Downloads/lumap visuals/app-ui/it_looks_wrong.png on purpose"]
fn render_it_looks_wrong_sheet() {
    let _settings = settings_guard();
    let _dir = config_dir();
    let mut e = open_demo();
    let scan = crate::editor::wall::tests::leaning_scan("left");
    e.project.output_mut("left").unwrap().scan = Some(scan.folder.to_string_lossy().into_owned());
    e.scans.put(scan);
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(760.0, 540.0))
        .with_pixels_per_point(1.5)
        .renderer(egui_kittest::wgpu::WgpuTestRenderer::default())
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app(e));
    h.state_mut().panels.home = false;
    h.state_mut().panels.workspace = crate::editor::panels::shell::Workspace::Design;
    h.state_mut().live.placed_reports = vec![PlacedReport {
        projector: "left".into(),
        moved: Some(true),
        say: "left has moved since its scan.".into(),
    }];
    h.state_mut().panels.looks_wrong.open_fresh();
    h.state_mut().panels.looks_wrong.selected = Some(Symptom::SlidOff);
    h.run_steps(4);

    let out_dir = std::env::var_os("LUMAP_VISUAL_OUT").map_or_else(
        || {
            std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map_or_else(std::env::temp_dir, PathBuf::from)
                .join("Downloads")
                .join("lumap visuals")
                .join("app-ui")
        },
        PathBuf::from,
    );
    std::fs::create_dir_all(&out_dir).unwrap();
    h.render()
        .unwrap()
        .save(out_dir.join("it_looks_wrong.png"))
        .unwrap();
}
