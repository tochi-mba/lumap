//! No room effect, present or to come, lights the border of the projector's light: every one
//! is drawn through `render` on a flat wall that fills more than the light, with a shadow in
//! the middle and one at the border, and checked against the one falloff.

#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::project::RoomTuning;

fn room(effect: RoomEffect) -> SourceKind {
    SourceKind::Room {
        projector: "left".into(),
        effect,
        color: [1.0; 4],
        speed: 1.0,
        text: String::new(),
        tuning: RoomTuning::default(),
    }
}

/// Draws `effect` for a second and checks every fifth frame against `reach`: nothing at all
/// on the border's band, and nowhere more light than the falloff lets through. True when it
/// lit anything.
fn checked(effect: RoomEffect, inputs: &Inputs, reach: &Reach) -> bool {
    let mut state = State::default();
    let mut drew = false;
    for i in 0..30 {
        let frame = render(
            &room(effect),
            inputs,
            &mut state,
            1.0 / 30.0,
            f64::from(i) / 30.0,
            0,
        );
        if i % 5 != 4 {
            continue;
        }
        assert_eq!((frame.width, frame.height), (reach.width, reach.height));
        for (n, px) in frame.rgba.chunks_exact(4).enumerate() {
            let (x, y) = (n as u32 % frame.width, n as u32 / frame.width);
            let most = 255.0 * reach.fade.get(x, y) + 1.0;
            if reach.dt.get(x, y) <= reach.band {
                assert_eq!(px, [0; 4], "{effect:?} lights the border at ({x}, {y})");
            }
            // What reaches the wall is the colour times the alpha.
            let alpha = f32::from(px[3]);
            let light = f32::from(px[0].max(px[1]).max(px[2])) * alpha / 255.0;
            assert!(
                alpha <= most && light <= most,
                "{effect:?} too bright at ({x}, {y}): {px:?}"
            );
            drew |= px[3] > 0;
        }
    }
    drew
}

#[test]
fn no_room_effect_lights_the_border_of_the_projector_s_light() {
    let dir = tempfile::tempdir().unwrap();
    let scan = Arc::new(crate::scan::beam_wall(dir.path().to_path_buf(), 2, None));
    let size = source_size(Some(&scan));
    assert_eq!(size, (213, 120));
    let reach = scan.reach_at(size);
    let mut lit = 0;
    for effect in RoomEffect::ALL {
        for at in [[0.5, 0.5], [0.01, 0.5]] {
            let inputs = Inputs {
                scan: Some(Arc::clone(&scan)),
                sim_pointer: Some((at, false)),
                ..Inputs::default()
            };
            lit += usize::from(checked(effect, &inputs, &reach));
        }
    }
    assert!(lit >= 4, "the effects drew something to check: {lit}");
}

#[test]
fn with_no_scan_the_edge_of_the_picture_is_the_border() {
    let reach = Reach::whole(640, 360);
    let inputs = Inputs {
        sim_pointer: Some(([0.01, 0.5], false)),
        ..Inputs::default()
    };
    // A shadow standing at the left edge of the picture: the fill fades out before it.
    assert!(checked(RoomEffect::ShadowFill, &inputs, &reach));
}
