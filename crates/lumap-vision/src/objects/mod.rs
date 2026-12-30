//! Object merge tree: replaces fixed-colour segmentation with watershed pieces joined by six
//! measured clues (colour, edge strength, depth step, plane coplanarity, compactness, and
//! containment).
//!
//! Pure and deterministic with zero external dependencies.

pub mod pick;
pub mod pieces;
pub mod tree;

pub use pick::{
    fallback_needed, pick_at_click, pick_candidates, second_click_hint, PickedObject,
    COLOUR_ONLY_NOTICE, SECOND_CLICK_HINT,
};
pub use pieces::{build_pieces, BorderStats, ObjectPiece, PieceMap};
pub use tree::{
    build_tree_from_pieces, merge_probability, BoundaryClues, MergeNode, MergeWeights, ObjectTree,
};

use crate::Rgba;

/// Default minimum piece size in pixels before tiny basins are absorbed into their weakest
/// neighbour.
pub const DEFAULT_MIN_PIECE_PX: usize = 24;

/// Builds a complete hierarchical [`ObjectTree`] from a camera photo plus optional per-pixel
/// depth and plane labels (both row-major `width * height`).
#[must_use]
pub fn build_object_tree(
    photo: &Rgba,
    depth: Option<&[f32]>,
    plane_labels: Option<&[Option<u16>]>,
) -> ObjectTree {
    let piece_map = build_pieces(photo, depth, plane_labels, DEFAULT_MIN_PIECE_PX);
    build_tree_from_pieces(piece_map, MergeWeights::default())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn synthetic_room() -> (Rgba, Vec<f32>, Vec<Option<u16>>) {
        let (w, h) = (160u32, 120u32);
        let n = (w * h) as usize;
        let mut depth = vec![2.0_f32; n];
        let mut planes = vec![Some(0u16); n];
        let mut data = Vec::with_capacity(n * 4);
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                // Panel inside door (same plane as door, darker paint).
                let px = if (32..64).contains(&x) && (30..85).contains(&y) {
                    depth[i] = 1.98;
                    planes[i] = Some(1);
                    [62, 46, 34, 255]
                } else if (20..76).contains(&x) && (15..108).contains(&y) {
                    // Door on wall.
                    depth[i] = 1.98;
                    planes[i] = Some(1);
                    [128, 98, 74, 255]
                } else if (100..144).contains(&x) && (55..105).contains(&y) {
                    // Box standing 30 cm in front of the wall.
                    depth[i] = 1.70;
                    planes[i] = Some(2);
                    [212, 158, 92, 255]
                } else {
                    [178, 178, 178, 255]
                };
                data.extend_from_slice(&px);
            }
        }
        let photo = Rgba {
            width: w,
            height: h,
            data,
        };
        (photo, depth, planes)
    }

    #[test]
    fn synthetic_wall_door_panel_and_box_build_nested_tree_with_plain_reasons() {
        let (photo, depth, planes) = synthetic_room();
        let tree = build_object_tree(&photo, Some(&depth), Some(&planes));
        assert!(tree.root.is_some());
        assert!(tree.pieces.len() >= 4, "got {} pieces", tree.pieces.len());
        let picked = pick_candidates(&tree, 200);
        assert!(picked.len() >= 3, "picked={picked:?}");

        let panel = picked
            .iter()
            .find(|p| p.bbox[0] >= 28 && p.bbox[2] <= 68 && p.pixel_count < 2600)
            .expect("panel candidate missing");
        let door = picked
            .iter()
            .find(|p| p.bbox[0] <= 24 && p.bbox[2] >= 72 && p.bbox[2] <= 82)
            .expect("door candidate missing");
        let box_obj = picked
            .iter()
            .find(|p| p.bbox[0] >= 96 && p.bbox[2] <= 148)
            .expect("box candidate missing");

        assert_eq!(panel.parent_node_id, Some(door.node_id));
        assert!(panel.depth_level >= 1);
        assert!(
            box_obj.reason.contains("in front of the wall"),
            "box reason={}",
            box_obj.reason
        );
        for p in &picked {
            let lower = p.reason.to_ascii_lowercase();
            for jargon in ["logistic", "watershed", "sigmoid", "sigma", "heuristic"] {
                assert!(!lower.contains(jargon), "jargon in reason: {}", p.reason);
            }
        }
    }

    #[test]
    fn flat_uniform_photo_returns_single_piece_and_no_objects() {
        let flat = Rgba::from_fn(48, 36, |_, _| [150, 150, 150, 255]);
        let tree = build_object_tree(&flat, None, None);
        assert_eq!(tree.pieces.len(), 1);
        assert!(pick_candidates(&tree, 10).is_empty());
    }

    #[test]
    fn merge_probability_separates_flat_border_from_real_depth_edge() {
        let w = MergeWeights::default();
        let same_flat = BoundaryClues {
            color_sim: 0.99,
            edge_strength: 0.1,
            depth_step: 0.0,
            plane_coplanarity: 1.0,
            compactness: 0.9,
            containment: 0.0,
        };
        let real_edge = BoundaryClues {
            color_sim: 0.3,
            edge_strength: 6.0,
            depth_step: 0.35,
            plane_coplanarity: 0.0,
            compactness: 0.7,
            containment: 0.0,
        };
        assert!(merge_probability(&same_flat, &w) < 0.15);
        assert!(merge_probability(&real_edge, &w) > 0.85);
    }

    #[test]
    fn first_click_picks_panel_and_second_click_steps_up_to_door() {
        let (photo, depth, planes) = synthetic_room();
        let tree = build_object_tree(&photo, Some(&depth), Some(&planes));
        let picked = pick_candidates(&tree, 200);
        // (45, 55) sits inside the door panel.
        let first = pick_at_click(&tree, &picked, 45, 55, None).expect("panel");
        assert!(first.parent_node_id.is_some());
        assert_eq!(second_click_hint(first), Some(SECOND_CLICK_HINT));
        let second = pick_at_click(&tree, &picked, 45, 55, Some(first.node_id)).expect("door");
        assert_eq!(Some(second.node_id), first.parent_node_id);
        assert!(second.pixel_count > first.pixel_count);
        assert_eq!(second_click_hint(second), None);
        // Clicking the empty wall corner returns None.
        assert!(pick_at_click(&tree, &picked, 5, 5, None).is_none());
        assert!(fallback_needed(2));
        assert!(!fallback_needed(3));
        assert_eq!(COLOUR_ONLY_NOTICE, "Found by colour only");
    }
}
