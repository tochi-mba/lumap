//! Tests that a locked surface refuses every shape, placement, mask, and delete edit in the
//! session with the single shared status line from [`lumap_core::lock_guard`], while live
//! playback values and single-step lock/unlock undo keep working.

use super::*;
use lumap_core::lock_guard::refusal_status;
use lumap_core::project::demo_project;

#[test]
fn locked_surface_refuses_warp_align_precise_masks_and_scan_fits() {
    let mut ed = Editor::new(demo_project(), None);
    let before = ed.project.surface("wall-left").unwrap().warp.clone();
    let want_msg = refusal_status("wall-left");
    ed.set_locked("wall-left", true);

    // Fill the whole picture / set_warp
    assert!(!ed.set_warp("wall-left", WarpKind::default()));
    assert_eq!(ed.status, want_msg);
    assert_eq!(ed.project.surface("wall-left").unwrap().warp, before);

    // Every Align choice
    for op in [
        AlignOp::FlipHorizontal,
        AlignOp::FlipVertical,
        AlignOp::RotateQuarter,
        AlignOp::FitOutput,
        AlignOp::Centre,
        AlignOp::MatchSourceAspect,
    ] {
        ed.status.clear();
        assert!(!ed.align("wall-left", op), "{op:?}");
        assert_eq!(ed.status, want_msg, "{op:?}");
        assert_eq!(ed.project.surface("wall-left").unwrap().warp, before);
    }

    // Batch align leaves a locked surface untouched and sets the exact status line
    ed.select_surface("wall-left", false);
    ed.status.clear();
    assert!(!ed.align_selected(AlignOp::FlipHorizontal));
    assert_eq!(ed.status, want_msg);
    assert_eq!(ed.project.surface("wall-left").unwrap().warp, before);

    // Arrow-key nudge path (translate_selected_surfaces) leaves a locked surface untouched
    ed.status.clear();
    assert!(!ed.translate_selected_surfaces(Vec2::new(0.05, -0.02)));
    assert_eq!(ed.status, want_msg);
    assert_eq!(ed.project.surface("wall-left").unwrap().warp, before);

    // Crop edit refuses on a locked surface with the exact status line
    let crop_before = ed.project.surface("wall-left").unwrap().crop;
    ed.status.clear();
    assert!(!ed.set_crop(
        "wall-left",
        Crop {
            x: 0.1,
            y: 0.1,
            w: 0.5,
            h: 0.5,
        }
    ));
    assert_eq!(ed.status, want_msg);
    assert_eq!(ed.project.surface("wall-left").unwrap().crop, crop_before);

    // Precise corner parameter patch
    ed.status.clear();
    assert!(!ed.set_param("/surface/wall-left/corner/0/x", ParamValue::Number(0.42)));
    assert_eq!(ed.status, want_msg);
    assert_eq!(ed.project.surface("wall-left").unwrap().warp, before);

    // Mask edit & add
    ed.status.clear();
    assert!(!ed.set_masks("wall-left", Vec::new()));
    assert_eq!(ed.status, want_msg);
    ed.status.clear();
    ed.add_mask("wall-left");
    assert_eq!(ed.status, want_msg);
    assert!(ed.project.surface("wall-left").unwrap().masks.is_empty());

    // Scan leveling & edge snap refuse with the same status line
    ed.status.clear();
    assert_eq!(ed.make_surface_level("wall-left").unwrap_err(), want_msg);
    ed.status.clear();
    assert_eq!(
        ed.snap_surface_to_edges("wall-left", None).unwrap_err(),
        want_msg
    );
}

#[test]
fn locked_surface_refuses_single_mask_and_batch_delete_with_exact_status() {
    let mut ed = Editor::new(demo_project(), None);
    let want_msg = refusal_status("wall-left");

    // Add a mask before locking, then try deleting the mask while locked.
    ed.add_mask("wall-left");
    let masks_before = ed.project.surface("wall-left").unwrap().masks.len();
    assert_eq!(masks_before, 1);
    ed.set_locked("wall-left", true);

    ed.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: Some(0),
    };
    ed.status.clear();
    ed.delete_selection();
    assert_eq!(ed.status, want_msg);
    assert_eq!(
        ed.project.surface("wall-left").unwrap().masks.len(),
        masks_before
    );

    // Single surface delete
    ed.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    ed.status.clear();
    ed.delete_selection();
    assert_eq!(ed.status, want_msg);
    assert!(ed.project.surface("wall-left").is_some());

    // Multi-select delete containing an unlocked surface plus a locked surface refuses both.
    ed.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    ed.extra_selected = vec!["wall-left".into()];
    ed.status.clear();
    ed.delete_selection();
    assert_eq!(ed.status, want_msg);
    assert!(ed.project.surface("logo").is_some());
    assert!(ed.project.surface("wall-left").is_some());
}

#[test]
fn locked_surface_allows_live_values_and_single_step_lock_unlock_undo() {
    let mut ed = Editor::new(demo_project(), None);
    ed.history.clear();

    ed.set_locked("wall-left", true);
    assert!(ed.is_locked("wall-left"));
    assert_eq!(ed.history.undo_len(), 1);
    assert_eq!(ed.history.undo_label(), Some("Lock wall-left"));

    // Live values (opacity, visible, level) still work on a locked surface.
    assert!(ed.set_param("/surface/wall-left/opacity", ParamValue::Number(0.5)));
    assert!(ed.set_param("/surface/wall-left/visible", ParamValue::Bool(false)));
    assert!(ed.set_param("/surface/wall-left/level", ParamValue::Number(0.75)));
    let s = ed.project.surface("wall-left").unwrap();
    assert_eq!((s.opacity, s.visible, s.level), (0.5, false, 0.75));
    ed.commit();

    let steps_before_unlock = ed.history.undo_len();
    ed.set_locked("wall-left", false);
    assert!(!ed.is_locked("wall-left"));
    assert_eq!(ed.history.undo_len(), steps_before_unlock + 1);
    assert_eq!(ed.history.undo_label(), Some("Unlock wall-left"));

    assert!(ed.undo());
    assert!(ed.is_locked("wall-left"));
}
