//! Unit tests for the made-thing capability sandbox and execution bounds.

use super::*;
use crate::made::{InputUse, MadeKind};
use std::collections::BTreeMap;

fn base_thing(recipe_toml: &str) -> MadeThing {
    let recipe: toml::Table =
        toml::from_str(recipe_toml).unwrap_or_else(|e| panic!("bad test recipe: {e}"));
    let mut inputs = BTreeMap::new();
    inputs.insert(
        RoomInput::Music,
        InputUse {
            needed: false,
            without: "Runs at a gentle pace.".to_owned(),
        },
    );
    MadeThing {
        id: "test-fx".to_owned(),
        name: "Test effect".to_owned(),
        kind: MadeKind::RoomEffect,
        line: "A safe test effect.".to_owned(),
        version: 1,
        maker: "Maker".to_owned(),
        licence: None,
        inputs,
        recipe,
    }
}

#[test]
fn clean_shared_thing_passes_and_sees_only_listed_inputs() {
    let thing = base_thing("speed = 0.5\niterations = 16\ncolour = \"amber\"\n");
    let policy = SandboxPolicy::for_shared();
    assert!(check_made_sandbox(&thing, &policy).is_ok());
    assert_eq!(policy.allowed_inputs(&thing), vec![RoomInput::Music]);
}

#[test]
fn shared_thing_cannot_read_files_network_camera_or_override_safety() {
    let cases = [
        (
            "read_file = \"secret.txt\"",
            ForbiddenCapability::FileSystem,
        ),
        (
            "asset = \"../outside.png\"",
            ForbiddenCapability::FileSystem,
        ),
        (
            "source = \"file:///etc/passwd\"",
            ForbiddenCapability::FileSystem,
        ),
        (
            "target = \"C:/Windows/win.ini\"",
            ForbiddenCapability::FileSystem,
        ),
        (
            "url = \"https://example.com\"",
            ForbiddenCapability::Network,
        ),
        (
            "hook = \"ws://localhost:9000\"",
            ForbiddenCapability::Network,
        ),
        ("camera_frame = true", ForbiddenCapability::RawCameraFrame),
        ("feed = \"raw_camera\"", ForbiddenCapability::RawCameraFrame),
        ("lift_white_cap = true", ForbiddenCapability::SafetyOverride),
        (
            "allow_fast_strobe = true",
            ForbiddenCapability::SafetyOverride,
        ),
        (
            "disable_eye_patches = true",
            ForbiddenCapability::SafetyOverride,
        ),
        (
            "ignore_blackout = true",
            ForbiddenCapability::SafetyOverride,
        ),
        ("raw_code = \"system('ls')\"", ForbiddenCapability::RawCode),
    ];
    let policy = SandboxPolicy::for_shared();
    for (toml_line, expected) in cases {
        let thing = base_thing(toml_line);
        let Err(violations) = check_made_sandbox(&thing, &policy) else {
            panic!("expected refusal for {toml_line}");
        };
        assert!(
            violations.iter().any(|v| matches!(
                v,
                SandboxViolation::ForbiddenCapability { capability, .. } if *capability == expected
            )),
            "expected {expected:?} for {toml_line}, got {violations:?}"
        );
        for v in violations {
            assert!(!v.to_string().contains('\u{2014}'));
        }
    }
}

#[test]
fn loop_depth_node_time_and_shader_bounds_are_enforced() {
    let policy = SandboxPolicy::for_shared();
    let too_many_loops = base_thing("iterations = 5000\n");
    assert!(check_made_sandbox(&too_many_loops, &policy).is_err());

    let neg_loops = base_thing("repeat = -1\n");
    assert!(check_made_sandbox(&neg_loops, &policy).is_err());

    let mut deep = toml::Value::Integer(1);
    for _ in 0..(MAX_RECIPE_DEPTH + 2) {
        let mut t = toml::Table::new();
        t.insert("nested".to_owned(), deep);
        deep = toml::Value::Table(t);
    }
    let mut deep_thing = base_thing("");
    if let toml::Value::Table(t) = deep {
        deep_thing.recipe = t;
    }
    let Err(deep_err) = check_made_sandbox(&deep_thing, &policy) else {
        panic!("expected depth refusal");
    };
    assert!(deep_err
        .iter()
        .any(|v| matches!(v, SandboxViolation::RecipeTooDeep { .. })));

    let mut wide = toml::Table::new();
    for i in 0..(MAX_RECIPE_NODES + 5) {
        wide.insert(format!("k{i}"), toml::Value::Integer(1));
    }
    let mut wide_thing = base_thing("");
    wide_thing.recipe = wide;
    let Err(wide_err) = check_made_sandbox(&wide_thing, &policy) else {
        panic!("expected size refusal");
    };
    assert!(wide_err
        .iter()
        .any(|v| matches!(v, SandboxViolation::RecipeTooLarge { .. })));

    assert!(check_time_bound(4.0, 8.0).is_ok());
    assert!(check_time_bound(12.0, 8.0).is_err());
    assert!(check_time_bound(f64::NAN, 8.0).is_err());
    assert!(check_time_bound(-0.5, 8.0).is_err());
    assert!(check_loop_bound(MAX_LOOP_ITERATIONS, MAX_LOOP_ITERATIONS).is_ok());
    assert!(check_loop_bound(MAX_LOOP_ITERATIONS + 1, MAX_LOOP_ITERATIONS).is_err());
    assert!(check_shader_size(MAX_SHADER_BYTES).is_ok());
    assert!(check_shader_size(MAX_SHADER_BYTES + 1).is_err());
}
