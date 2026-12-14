//! Property-based & fuzz robustness tests for `lumap-core` parsers, geometry, `SafeMap`, and `RuleEngine`.
#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::too_many_lines)]

use lumap_core::companion::{CompanionConfig, DeadZone, DeadZoneReason, SafeMap};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::mapping::Mapping;
use lumap_core::project::Project;
use lumap_core::rules::{
    Notification, Rule, RuleAction, RuleCondition, RuleContext, RuleEngine, RuleEvent, RuleTrigger,
};
use lumap_core::warp::{BezierMesh, Quad, Warp};
use proptest::prelude::*;

fn weird_f64() -> impl Strategy<Value = f64> {
    prop_oneof![
        -1e4_f64..1e4_f64,
        -2.0_f64..2.0_f64,
        Just(0.0_f64),
        Just(f64::NAN),
        Just(f64::INFINITY),
        Just(f64::NEG_INFINITY),
    ]
}

fn weird_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        -2.0_f32..2.0_f32,
        Just(0.0_f32),
        Just(f32::NAN),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn toml_parsers_never_panic_on_arbitrary_text(s in ".*") {
        let _ = Project::from_toml(&s);
        let _ = Mapping::from_toml(&s);
    }

    #[test]
    fn geometry_warp_and_homography_tolerate_extreme_and_nan_inputs(
        coords in prop::collection::vec(weird_f64(), 8),
        density in 0u32..8,
        u in weird_f64(),
        v in weird_f64(),
    ) {
        let pts = [
            Vec2::new(coords[0], coords[1]),
            Vec2::new(coords[2], coords[3]),
            Vec2::new(coords[4], coords[5]),
            Vec2::new(coords[6], coords[7]),
        ];
        if let Ok(h) = Homography::from_points(pts, [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ]) {
            if let Some(mapped) = h.map(Vec2::new(u, v)) {
                assert!(mapped.x.is_finite() || !u.is_finite() || !v.is_finite());
            }
        }
        let quad = Quad { corners: pts };
        if let Ok(mesh) = quad.tessellate(density) {
            for pos in &mesh.positions {
                assert!(pos.is_finite());
            }
        }
        if let Ok(bez) = BezierMesh::flat(2, 2) {
            let mut b = bez;
            b.set_point(1, 1, pts[0]);
            let _ = b.tessellate(density);
        }
    }

    #[test]
    fn safemap_resolve_never_panics_or_emits_nan(
        x in weird_f32(),
        y in weird_f32(),
        w in weird_f32(),
        h in weird_f32(),
        zx in weird_f32(),
        zy in weird_f32(),
    ) {
        let mut cfg = CompanionConfig::default();
        cfg.dead_zones.push(DeadZone {
            id: "dz".into(),
            label: "Fuzz".into(),
            rect: [zx, zy, 0.25, 0.25],
            reason: DeadZoneReason::UserBlocked,
            outline: Vec::new(),
        });
        let map = SafeMap::build(
            &cfg,
            &[("wall".into(), [0.05, 0.05, 0.9, 0.9])],
            None,
            None,
        );
        let placed = map.resolve([x, y], [w, h]);
        assert!(placed.position[0].is_finite() && placed.position[1].is_finite());
        assert!(placed.legibility.is_finite());
    }

    #[test]
    fn rule_engine_respects_enabled_cooldown_and_show_guard(
        enabled in any::<bool>(),
        run_during_show in any::<bool>(),
        show_running in any::<bool>(),
        ambient_on in any::<bool>(),
        cooldown_s in 0.0_f64..120.0_f64,
        hour in 0u8..24,
        topic in "[a-z*]{0,12}",
    ) {
        let rule = Rule {
            id: "r1".into(),
            name: "Fuzz rule".into(),
            enabled,
            trigger: RuleTrigger::Notification { topic: topic.clone() },
            conditions: vec![RuleCondition::AmbientIs { on: true }],
            run_during_show,
            actions: vec![RuleAction::WallToast {
                text: "ok".into(),
                duration_ms: 1000,
            }],
            cooldown_seconds: cooldown_s,
        };
        let mut engine = RuleEngine::default();
        let ev = RuleEvent::Notification(Notification::new("app", &topic, "msg"));
        let ctx = RuleContext {
            hour,
            ambient_on,
            show_running,
            sun_up: false,
        };
        let fired = engine.evaluate_with_context(std::slice::from_ref(&rule), &ev, &ctx, 100.0);
        if !enabled || !ambient_on || (show_running && !run_during_show) {
            assert!(fired.is_empty());
        }
        // Zero-elapsed repeat within positive cooldown never double-fires.
        if !fired.is_empty() && cooldown_s > 1.0 {
            let again = engine.evaluate_with_context(
                std::slice::from_ref(&rule),
                &ev,
                &ctx,
                100.0 + 0.05,
            );
            assert!(again.is_empty());
        }
    }
}
