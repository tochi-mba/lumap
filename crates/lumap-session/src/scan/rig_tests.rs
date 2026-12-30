#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use tempfile::TempDir;

fn sample_cam(focal_px: f64, k1: f64, day: u64) -> CameraLens {
    CameraLens {
        focal_px,
        focal_err_px: 12.0,
        k1,
        k1_err: 0.01,
        date_day: day,
    }
}

fn sample_proj(fx: f64, fy: f64, lean_deg: f64, day: u64) -> ProjectorLens {
    ProjectorLens {
        focal_x: fx,
        focal_y: fy,
        squash: fy / fx,
        lean_deg,
        axis_x_px: 960.0,
        axis_y_px: 540.0,
        focal_err_px: 15.0,
        axis_err_px: 4.0,
        date_day: day,
    }
}

#[test]
fn fingerprint_hides_device_name_and_separates_sizes() {
    let name = "test-phone-alpha";
    let fp_a = fingerprint(name, 1280, 720);
    let fp_b = fingerprint(name, 1920, 1080);
    let fp_c = fingerprint("test-phone-beta", 1280, 720);
    assert_eq!(fp_a.len(), 32);
    assert!(!fp_a.contains("phone"));
    assert!(!fp_a.contains("alpha"));
    assert_eq!(fp_a, fingerprint(name, 1280, 720));
    assert_ne!(fp_a, fp_b);
    assert_ne!(fp_a, fp_c);
}

#[test]
fn only_rung_one_records_and_at_most_three_entries_are_kept() {
    let mut mem = RigMemory::default();
    assert!(!mem.record_camera(
        "test-phone-alpha",
        1280,
        720,
        sample_cam(900.0, 0.02, 1),
        false
    ));
    assert!(mem.latest_camera("test-phone-alpha", 1280, 720).is_none());

    for day in 1..=5_u64 {
        assert!(mem.record_camera(
            "test-phone-alpha",
            1280,
            720,
            sample_cam(900.0 + day as f64, 0.02, day),
            true,
        ));
    }
    let cam_entries = mem.camera_entries("test-phone-alpha", 1280, 720);
    assert_eq!(cam_entries.len(), MAX_ENTRIES);
    assert_eq!(
        cam_entries.iter().map(|e| e.date_day).collect::<Vec<_>>(),
        vec![5, 4, 3]
    );

    // Invalid entry is refused even on rung 1.
    let mut bad = sample_cam(f64::NAN, 0.0, 6);
    assert!(!mem.record_camera("test-phone-alpha", 1280, 720, bad, true));
    bad.focal_px = -10.0;
    assert!(!mem.record_camera("test-phone-alpha", 1280, 720, bad, true));
}

#[test]
fn loose_guess_widens_focal_by_two_percent_and_axis_by_ten_pixels() {
    let cam = sample_cam(1000.0, 0.03, 1);
    let cam_wide = cam.loose_guess();
    assert!((cam_wide.focal_err_px - 32.0).abs() < 1e-9);
    let est = cam.loose_focal_estimate();
    assert!((est.focal_px - 1000.0).abs() < 1e-9);
    assert!((est.error_share - 0.032).abs() < 1e-9);

    let proj = sample_proj(1500.0, 1350.0, 2.5, 1);
    let proj_wide = proj.loose_guess();
    assert!((proj_wide.focal_err_px - 45.0).abs() < 1e-9);
    assert!((proj_wide.axis_err_px - 14.0).abs() < 1e-9);
}

#[test]
fn join_test_distinguishes_same_moved_zoom_and_shape_changes() {
    let old = sample_proj(1500.0, 1350.0, 2.5, 1);

    // Same lens, unmoved pose.
    assert_eq!(
        classify_projector_change(&old, &old, 10.0, 4.0, Some(0.4)),
        LensChange::Same
    );
    assert!(can_reuse_pose(0.4, LensChange::Same));
    assert_eq!(LensChange::Same.notice(), None);

    // Same lens, pose moved (misfit >= 1.0 per pair).
    let moved = classify_projector_change(&old, &old, 10.0, 4.0, Some(1.6));
    assert_eq!(moved, LensChange::Moved);
    assert!(!can_reuse_pose(0.4, LensChange::Moved));
    assert_eq!(moved.notice(), Some(MOVED_NOTICE));

    // Zoom changed by 5% (both focal scales move alike).
    let zoomed = sample_proj(1500.0 * 1.05, 1350.0 * 1.05, 2.5, 2);
    let z = classify_projector_change(&old, &zoomed, 40.0, 5.0, Some(3.0));
    assert_eq!(z, LensChange::ZoomChanged);
    assert_eq!(z.notice(), Some(ZOOM_CHANGED_NOTICE));

    // Keystone/aspect changed (squash or lean shifts).
    let shaped = sample_proj(1500.0, 1350.0 * 0.94, 4.0, 2);
    let s = classify_projector_change(&old, &shaped, 40.0, 5.0, Some(3.0));
    assert_eq!(s, LensChange::ShapeChanged);
    assert_eq!(s.notice(), Some(SHAPE_CHANGED_NOTICE));

    // Camera join test (2 dof chi2 threshold 9.210).
    assert_eq!(classify_camera_change(12.0, 5.0), LensChange::Same);
    assert_eq!(classify_camera_change(20.0, 5.0), LensChange::ZoomChanged);

    // Inverse-variance join shrinks uncertainty.
    let a = sample_cam(900.0, 0.02, 1);
    let b = sample_cam(910.0, 0.025, 2);
    let joined = join_camera(&a, &b);
    assert!(joined.focal_err_px < a.focal_err_px);
    assert!((joined.focal_px - 905.0).abs() < 1e-9);
    assert_eq!(joined.date_day, 2);

    let pj = join_projector(&old, &sample_proj(1510.0, 1360.0, 2.5, 3));
    assert!(pj.focal_err_px < old.focal_err_px);
    assert_eq!(pj.date_day, 3);
}

#[test]
fn save_load_hides_names_ignores_corrupt_or_old_files_and_forgets() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(FILE_NAME);
    let mut mem = RigMemory::default();
    let cam_id = "test-phone-secret-name";
    let proj_id = "test-proj-secret-id";
    assert!(mem.record_camera(cam_id, 1280, 720, sample_cam(911.0, 0.03, 100), true));
    assert!(mem.record_projector(
        proj_id,
        1920,
        1080,
        sample_proj(1500.0, 1350.0, 2.5, 100),
        true
    ));
    mem.save_to(&path).unwrap();

    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(
        !raw.contains(cam_id),
        "camera name must never appear in rig.toml"
    );
    assert!(
        !raw.contains(proj_id),
        "projector id must never appear in rig.toml"
    );
    assert!(raw.contains(&fingerprint(cam_id, 1280, 720)));

    let loaded = RigMemory::load_from(&path);
    assert_eq!(loaded, mem);

    // Broken TOML is ignored without panic.
    std::fs::write(&path, "not valid = [toml").unwrap();
    assert_eq!(RigMemory::load_from(&path), RigMemory::default());

    // Older or unknown version is ignored without panic.
    std::fs::write(&path, "version = 0\n").unwrap();
    assert_eq!(RigMemory::load_from(&path), RigMemory::default());
    std::fs::write(&path, "version = 99\n").unwrap();
    assert_eq!(RigMemory::load_from(&path), RigMemory::default());

    // Forget removes the file cleanly and is idempotent.
    assert!(RigMemory::forget_at(&path).unwrap());
    assert!(!path.exists());
    assert!(!RigMemory::forget_at(&path).unwrap());
}

#[test]
fn rig_path_honours_config_dir_override() {
    let custom = TempDir::new().unwrap();
    let p = rig_path_in(Some(custom.path().as_os_str().to_owned())).unwrap();
    assert_eq!(p, custom.path().join(FILE_NAME));
}
