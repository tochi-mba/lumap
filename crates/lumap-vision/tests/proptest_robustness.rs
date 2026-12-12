//! Property-based & fuzz robustness tests for `lumap-vision` distortion, homography, optics, lint, and glare.
#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use lumap_core::geom::Vec2;
use lumap_vision::{
    ambient_lint::{self, LintInput},
    correspondence::Correspondence,
    focus,
    glare::{self, GlareSettings},
    homography,
    lens::LensDistortion,
    Gray, Rgba,
};
use proptest::prelude::*;

fn maybe_nan_f64() -> impl Strategy<Value = f64> {
    prop_oneof![
        -500.0_f64..500.0_f64,
        Just(0.0_f64),
        Just(f64::NAN),
        Just(f64::INFINITY),
        Just(f64::NEG_INFINITY),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn lens_and_homography_never_panic_on_degenerate_or_nan_inputs(
        k1 in -1.5_f64..1.5_f64,
        k2 in -1.0_f64..1.0_f64,
        px in maybe_nan_f64(),
        py in maybe_nan_f64(),
        pairs in prop::collection::vec((maybe_nan_f64(), maybe_nan_f64(), maybe_nan_f64(), maybe_nan_f64()), 0..8),
    ) {
        let lens = LensDistortion {
            k1,
            k2,
            cx: 160.0,
            cy: 90.0,
            scale: 160.0,
        };
        let p = Vec2::new(px, py);
        let d = lens.distort(p);
        let u = lens.undistort(p);
        if p.is_finite() {
            assert!(d.is_finite());
            assert!(u.is_finite());
        }
        let raw_pairs: Vec<(Vec2, Vec2)> = pairs
            .into_iter()
            .map(|(a, b, c, d)| (Vec2::new(a, b), Vec2::new(c, d)))
            .collect();
        let _ = homography::fit(&raw_pairs);
        let _ = homography::fit_undistorted(&raw_pairs, &lens);
    }

    #[test]
    fn optics_lint_and_glare_tolerate_arbitrary_dimensions_and_pixels(
        fill in any::<u8>(),
        bright in any::<u8>(),
        cells in 1u32..16,
    ) {
        let (cw, ch, pw, ph) = (32u32, 24u32, 64u32, 48u32);
        let corr = Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: pw,
            proj_h: ph,
            confidence: vec![255; (cw * ch) as usize],
            band: Vec::new(),
            proj: (0..cw * ch)
                .map(|i| [(i % pw) as f32, ((i / pw) % ph) as f32])
                .collect(),
        };
        let map = corr.invert();
        let sharp = Rgba::from_gray(&Gray::from_fn(cw, ch, |_, _| fill));
        let white = Gray::from_fn(cw, ch, |_, _| bright);
        let black = Gray::from_fn(cw, ch, |_, _| fill.min(bright));

        let optics = focus::room_optics(&sharp, &map, &white, &black, cells);
        assert!(optics.ambient.iter().all(|v| v.is_finite()));

        let proj_frame = Rgba::from_gray(&Gray::from_fn(pw, ph, |_, _| bright));
        let quad = [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ];
        let _ = ambient_lint::check(&LintInput {
            frame: &proj_frame,
            surface_quad: quad,
            proj_size: (pw, ph),
            features: &[],
            white: Some(&white),
            is_text_or_clock: true,
        });

        let report = glare::analyze(
            "left",
            &white,
            &black,
            &corr,
            &[],
            GlareSettings::default(),
        );
        assert!(report.max_window_luma.is_finite());
        assert!(report.stray_fraction.is_finite());
    }
}
