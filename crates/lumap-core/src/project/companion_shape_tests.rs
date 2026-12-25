//! Tests for aspect-aware companion surface placement.

use super::*;

#[test]
fn with_companion_respects_scanned_wall_aspect_and_preserves_width() {
    let mut p = demo_project();
    p.outputs[0].width = 1920;
    p.outputs[0].height = 1080;
    let out_id = p.outputs[0].id.clone();

    // When a scan gives a tilted-wall aspect (e.g., 1.25), height follows width * proj * aspect.
    let tilted = p.with_companion_aspect(&out_id, [0.5, 0.5], 0.24, 1.25);
    let s = tilted
        .surface(crate::companion::COMPANION_SURFACE_ID)
        .unwrap();
    let WarpKind::Quad(q) = &s.warp else {
        panic!("companion surface should be a quad");
    };
    let w_norm = q.corners[1].x - q.corners[0].x;
    let h_norm = q.corners[2].y - q.corners[0].y;
    assert!((w_norm - 0.24).abs() < 1e-6);
    let expected_h = 0.24 * (1920.0 / 1080.0) * 1.25;
    assert!((h_norm - expected_h).abs() < 1e-6);

    // Passing the aspect-corrected [w_norm, h_norm] to with_companion preserves it.
    let kept = p.with_companion(&out_id, [0.5, 0.5], [w_norm as f32, h_norm as f32]);
    let ks = kept
        .surface(crate::companion::COMPANION_SURFACE_ID)
        .unwrap();
    let WarpKind::Quad(kq) = &ks.warp else {
        panic!("companion surface should be a quad");
    };
    assert!(((kq.corners[2].y - kq.corners[0].y) - expected_h).abs() < 1e-5);
}
