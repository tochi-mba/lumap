use super::*;
use crate::scene::Post;
use lumap_core::blend::BlendCurve;

#[test]
fn post_uniforms_mirror_post() {
    let mut post = Post {
        blend: lumap_core::blend::EdgeBlend::none(),
        color: lumap_core::project::ColorAdjust {
            brightness: 1.5,
            contrast: 0.5,
            gamma: 2.0,
            sharpen: 0.5,
            gain: [1.0, 0.76, 0.79],
            linear_light: false,
        },
        master: 0.7,
        blackout: true,
    };
    post.blend.right.width = 0.3;
    post.blend.right.curve = BlendCurve::Cosine;
    post.blend.top.curve = BlendCurve::Linear;
    post.blend.gamma = 99.0;
    let u = PostUniforms::from_post(&post, false);
    assert_eq!(u.widths, [0.0, 0.3, 0.0, 0.0]);
    assert_eq!(u.curves, [1, 2, 0, 1]);
    assert_eq!(
        u.params,
        [4.0, 1.5, 0.5, 2.0],
        "gamma sanitised to the 4.0 ceiling"
    );
    assert_eq!(u.params2, [0.7, 1.0, 0.5, 0.0]);
    assert_eq!(PostUniforms::from_post(&post, true).params2[3], 1.0);
    assert_eq!(u.gain, [1.0, 0.76, 0.79, 1.0]);
}

#[test]
fn blend_states_are_distinct() {
    let states: Vec<_> = [
        BlendMode::Normal,
        BlendMode::Add,
        BlendMode::Multiply,
        BlendMode::Screen,
    ]
    .into_iter()
    .map(blend_state)
    .collect();
    for i in 0..4 {
        for j in (i + 1)..4 {
            assert_ne!(states[i], states[j]);
        }
    }
}

#[test]
fn windows_prefers_dx12_unless_the_environment_says_otherwise() {
    assert_eq!(preferred_backends_for(None, true), wgpu::Backends::DX12);
    assert_eq!(preferred_backends_for(Some(""), true), wgpu::Backends::DX12);
    assert_eq!(
        preferred_backends_for(Some("nonsense"), true),
        wgpu::Backends::DX12
    );
    assert_eq!(
        preferred_backends_for(Some("vulkan"), true),
        wgpu::Backends::VULKAN
    );
    assert_eq!(
        preferred_backends_for(Some("vulkan,dx12"), false),
        wgpu::Backends::VULKAN | wgpu::Backends::DX12
    );
    assert_eq!(preferred_backends_for(None, false), wgpu::Backends::PRIMARY);
    assert!(!instance_descriptor().backends.is_empty());
}

#[test]
fn a_mirrored_or_folded_mesh_is_drawn_and_a_broken_one_is_not() {
    use crate::gpu_draw::drawable;
    use lumap_core::warp::{Quad, Warp};
    use lumap_core::Vec2;
    let plain = Quad::full_frame().tessellate(1).unwrap();
    assert!(drawable(&plain));
    // Left and right swapped: every triangle winds the other way, and is still drawn.
    let mirrored = Quad {
        corners: [
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, 0.0),
            Vec2::new(0.0, 1.0),
            Vec2::new(1.0, 1.0),
        ],
    }
    .tessellate(1)
    .unwrap();
    assert!(!mirrored.is_well_formed() && drawable(&mirrored));
    let mut folded = plain.clone();
    folded.positions[1] = Vec2::new(-1.0, 1.5);
    assert!(drawable(&folded));
    let mut short = plain.clone();
    short.texcoords.pop();
    assert!(!drawable(&short));
    let mut nan = plain.clone();
    nan.positions[0] = Vec2::new(f64::NAN, 0.0);
    assert!(!drawable(&nan));
    let mut far = plain;
    far.indices[0] = 99;
    assert!(!drawable(&far));
}
