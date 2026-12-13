use super::super::panels::steps::map_views::{
    aux_only_hatch_boxes, drag_surface_corner_in_view, SeenFrom,
};
use super::super::scan::multicam::AuxScanView;
use super::super::scan::{ScanData, ScanInfo};
use super::*;
use lumap_core::geom::Vec2;
use lumap_core::project::CameraRole;
use lumap_core::warp::WarpKind;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::{Gray, Rgba};

#[test]
fn seen_from_side_view_drags_surface_corner_and_hatches_aux_only_areas() {
    let mut editor = Editor::new(demo_project(), None);
    let out_id = editor.project.outputs[0].id.clone();
    let surf_id = editor.project.surfaces[0].id.clone();

    let (w, h) = (32u32, 24u32);
    // Main sees x in 0..20. Side camera sees x in 8..32 (so 20..32 is aux-only!).
    let mut main_proj = vec![[f32::NAN, f32::NAN]; (w * h) as usize];
    let mut side_proj = vec![[f32::NAN, f32::NAN]; (w * h) as usize];
    for y in 0..h {
        for x in 0..20 {
            main_proj[(y * w + x) as usize] = [x as f32, y as f32];
        }
        for x in 8..w {
            side_proj[(y * w + x) as usize] = [x as f32, y as f32];
        }
    }
    let main_corr = Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        proj: main_proj,
        confidence: vec![220; (w * h) as usize],
        band: Vec::new(),
    };
    let side_corr = Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        proj: side_proj,
        confidence: vec![220; (w * h) as usize],
        band: Vec::new(),
    };
    let scan_dir = std::env::temp_dir().join("lumap-seen-from-test");
    let mut scan = ScanData::build(
        &out_id,
        scan_dir.clone(),
        "Main Cam",
        main_corr,
        Gray::from_fn(w, h, |_, _| 200),
        Gray::from_fn(w, h, |_, _| 20),
        &Rgba::new(w, h),
        &lumap_vision::graycode::ScanStats::default(),
    );
    editor.project.outputs[0].scan = Some(scan_dir.display().to_string());
    scan.views.insert(
        "side".into(),
        AuxScanView {
            camera_id: "side".into(),
            camera_name: "Side Cam".into(),
            role: CameraRole::SecondView,
            map: side_corr.invert(),
            corr: side_corr,
            white: Gray::from_fn(w, h, |_, _| 200),
            black: Gray::from_fn(w, h, |_, _| 20),
            stats: ScanInfo {
                camera: "Side Cam".into(),
                ..scan.stats.clone()
            },
            lag_ms: 150,
        },
    );
    editor.scans.put(scan);

    let hatch = aux_only_hatch_boxes(&editor.scans.get(&out_id).unwrap());
    assert!(
        !hatch.is_empty(),
        "areas seen only by side camera should hatch in Main view"
    );

    let mut h = harness(editor);
    design_surfaces(&mut h);
    h.get_by_role_and_label(Role::ComboBox, "Seen from").click();
    settle(&mut h);
    click(&mut h, "Camera: side");
    assert_eq!(
        h.state().canvas.seen_from,
        SeenFrom::AuxCamera("side".into())
    );

    let before = match surface_warp(&h, &surf_id) {
        WarpKind::Quad(q) => q.corners[0],
        WarpKind::Bezier(_) => panic!("expected quad"),
    };
    assert!(drag_surface_corner_in_view(
        &mut h.state_mut().editor,
        &surf_id,
        0,
        &SeenFrom::AuxCamera("side".into()),
        Vec2::new(0.75, 0.5),
    ));
    let after = match surface_warp(&h, &surf_id) {
        WarpKind::Quad(q) => q.corners[0],
        WarpKind::Bezier(_) => panic!("expected quad"),
    };
    assert!(
        after.distance(before) > 0.05,
        "dragging corner in side view must move surface corner in projector space"
    );
}
