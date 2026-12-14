//! End-to-end tests of the headless subcommands, run as a real subprocess.

#![allow(clippy::unwrap_used)]

use assert_cmd::Command;
use predicates::prelude::*;
use std::path::Path;

/// `LUMAP_REQUIRE_GPU` demands the GPU path; an empty value counts as unset.
fn require_gpu() -> bool {
    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty())
}

fn lumap() -> Command {
    let mut c = Command::cargo_bin("lumap").unwrap();
    c.env("RUST_LOG", "warn");
    c
}

fn demo(dir: &Path) -> std::path::PathBuf {
    let path = dir.join("demo.lumap.toml");
    lumap()
        .args(["new", path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("wrote"));
    path
}

#[test]
fn new_refuses_to_overwrite_without_force() {
    let dir = tempfile::tempdir().unwrap();
    let path = demo(dir.path());
    lumap()
        .args(["new", path.to_str().unwrap()])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--force"));
    lumap()
        .args(["new", path.to_str().unwrap(), "--force"])
        .assert()
        .success();
}

#[test]
fn validate_reports_and_exits_by_severity() {
    let dir = tempfile::tempdir().unwrap();
    let path = demo(dir.path());
    lumap()
        .args(["validate", path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("0 error(s)"));
    let broken = dir.path().join("broken.lumap.toml");
    std::fs::write(
        &broken,
        "schema_version = 1\n[[surfaces]]\nid = \"s\"\noutput = \"ghost\"\nsource = \"ghost\"\n",
    )
    .unwrap();
    lumap()
        .args(["validate", broken.to_str().unwrap()])
        .assert()
        .code(1)
        .stdout(
            predicate::str::contains("unknown output \"ghost\"")
                .and(predicate::str::contains("2 error(s)")),
        );
    lumap()
        .args([
            "validate",
            dir.path().join("missing.toml").to_str().unwrap(),
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("loading"));
    let junk = dir.path().join("junk.toml");
    std::fs::write(&junk, "schema_version = 99\n").unwrap();
    lumap()
        .args(["validate", junk.to_str().unwrap()])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("newer"));
}

#[test]
fn migrate_rewrites_legacy_files() {
    let dir = tempfile::tempdir().unwrap();
    let legacy = dir.path().join("old.toml");
    std::fs::write(&legacy, "[[outputs]]\nid = \"a\"\nsize = [640, 360]\n").unwrap();
    let out = dir.path().join("new.toml");
    lumap()
        .args([
            "migrate",
            legacy.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("schema 2"));
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("schema_version = 2") && text.contains("width = 640"));
    assert!(
        std::fs::read_to_string(&legacy).unwrap().contains("size"),
        "original untouched with --out"
    );
    lumap()
        .args(["migrate", legacy.to_str().unwrap()])
        .assert()
        .success();
    assert!(std::fs::read_to_string(&legacy)
        .unwrap()
        .contains("schema_version = 2"));
}

#[test]
fn render_writes_pngs_with_the_software_renderer() {
    let dir = tempfile::tempdir().unwrap();
    let path = demo(dir.path());
    let out = dir.path().join("frames");
    lumap()
        .args([
            "render",
            path.to_str().unwrap(),
            "--software",
            "--size",
            "128x72",
            "--out",
            out.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("left.png")
                .and(predicate::str::contains("right.png"))
                .and(predicate::str::contains("software")),
        );
    let img = image::open(out.join("left.png")).unwrap();
    assert_eq!((img.width(), img.height()), (128, 72));
    // Single output to a file path, at native size.
    let single = dir.path().join("right.png");
    lumap()
        .args([
            "render",
            path.to_str().unwrap(),
            "--software",
            "-o",
            "right",
            "--out",
            single.to_str().unwrap(),
        ])
        .assert()
        .success();
    assert_eq!(image::open(&single).unwrap().width(), 1920);
    lumap()
        .args([
            "render",
            path.to_str().unwrap(),
            "--software",
            "-o",
            "ghost",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("unknown output"));
    lumap()
        .args(["render", path.to_str().unwrap(), "--size", "nope"])
        .assert()
        .failure();
}

#[test]
fn render_uses_the_gpu_when_one_is_available() {
    let dir = tempfile::tempdir().unwrap();
    let path = demo(dir.path());
    let out = dir.path().join("gpu.png");
    let assert = lumap()
        .args([
            "render",
            path.to_str().unwrap(),
            "-o",
            "left",
            "--size",
            "64x36",
            "--out",
            out.to_str().unwrap(),
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).to_string();
    if require_gpu() {
        assert!(stdout.contains("(64x36, gpu)"), "{stdout}");
    }
    assert!(out.exists());
}

#[test]
fn render_refuses_invalid_projects_and_empty_ones() {
    let dir = tempfile::tempdir().unwrap();
    let broken = dir.path().join("broken.lumap.toml");
    std::fs::write(
        &broken,
        "schema_version = 1\n[[surfaces]]\nid = \"s\"\noutput = \"ghost\"\nsource = \"ghost\"\n",
    )
    .unwrap();
    lumap()
        .args(["render", broken.to_str().unwrap(), "--software"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("lumap validate"));
    let empty = dir.path().join("empty.lumap.toml");
    std::fs::write(&empty, "schema_version = 1\n").unwrap();
    lumap()
        .args(["render", empty.to_str().unwrap(), "--software"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("no outputs"));
}

#[test]
fn help_and_version() {
    lumap()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("render").and(predicate::str::contains("validate")));
    lumap()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("lumap"));
}

#[test]
fn new_with_a_look_puts_it_on_every_surface_and_looks_lists_them() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fire.lumap.toml");
    lumap()
        .args(["new", path.to_str().unwrap(), "--look", "campfire"])
        .assert()
        .success();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("look-campfire"), "{text}");
    assert!(text.contains("pattern = \"fire\""), "{text}");
    lumap()
        .args(["validate", path.to_str().unwrap()])
        .assert()
        .success();
    lumap()
        .args([
            "new",
            dir.path().join("x.lumap.toml").to_str().unwrap(),
            "--look",
            "nope",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("lumap looks"));
    lumap()
        .arg("looks")
        .assert()
        .success()
        .stdout(predicate::str::contains("Campfire").and(predicate::str::contains("Edges")));
}

#[test]
fn export_stage_complete_writes_the_whole_game_kit() {
    let dir = tempfile::tempdir().unwrap();
    let project_path = demo(dir.path());
    let kit_dir = dir.path().join("game-kit");
    lumap()
        .args([
            "export-stage",
            project_path.to_str().unwrap(),
            "--out",
            kit_dir.to_str().unwrap(),
            "--complete",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("complete game kit"));
    assert!(kit_dir.join("stage.json").exists());
    assert!(kit_dir.join("baked_warp.json").exists());
    assert!(kit_dir.join("unity/urp/LumapBakedWarpURP.shader").exists());
    assert!(kit_dir
        .join("unity/hdrp/LumapBakedWarpHDRP.shader")
        .exists());
    assert!(kit_dir.join("godot/lumap_stage.gd").exists());
}

#[test]
fn mapping_stage_ambient_and_icon_cli_subcommands_work_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let project_path = demo(dir.path());
    let mut project = lumap_core::project::Project::load(&project_path).unwrap();
    project.ambient.pieces.push(lumap_core::project::Piece::new(
        "clock-piece",
        "wall-left",
        "bars",
    ));
    project.save(&project_path).unwrap();

    // 1. export-mapping & import-mapping
    let exported_map = dir.path().join("spot.lumap-map.toml");
    lumap()
        .args([
            "export-mapping",
            project_path.to_str().unwrap(),
            "--out",
            exported_map.to_str().unwrap(),
            "--name",
            "Desk Wall",
            "--no-scans",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("exported"));
    let map_toml = std::fs::read_to_string(&exported_map).unwrap();
    assert!(map_toml.contains("Desk Wall"));

    let merged_show = dir.path().join("merged.lumap.toml");
    lumap()
        .args([
            "import-mapping",
            project_path.to_str().unwrap(),
            exported_map.to_str().unwrap(),
            "--out",
            merged_show.to_str().unwrap(),
        ])
        .assert()
        .success();
    lumap()
        .args(["validate", merged_show.to_str().unwrap()])
        .assert()
        .success();

    // 2. mappings (isolated via LUMAP_CONFIG_DIR)
    let cfg_dir = dir.path().join("config");
    let map_store = cfg_dir.join("mappings");
    std::fs::create_dir_all(&map_store).unwrap();
    std::fs::copy(&exported_map, map_store.join("desk-wall.lumap-map.toml")).unwrap();
    lumap()
        .env("LUMAP_CONFIG_DIR", &cfg_dir)
        .arg("mappings")
        .assert()
        .success()
        .stdout(predicate::str::contains("Desk Wall"));

    // 3. export-stage (+ --baked-warp)
    let stage_dir = dir.path().join("stage-kit");
    lumap()
        .args([
            "export-stage",
            project_path.to_str().unwrap(),
            "--out",
            stage_dir.to_str().unwrap(),
            "--baked-warp",
        ])
        .assert()
        .success();
    assert!(stage_dir.join("stage.json").exists());
    assert!(stage_dir.join("stage_template.png").exists());
    assert!(stage_dir.join("baked_warp.json").exists());
    assert!(stage_dir.join("LumapBakedWarp.shader").exists());

    // 4. render --ambient --software
    let ambient_dir = dir.path().join("ambient-frames");
    lumap()
        .env("LUMAP_CLOCK_TIME", "10:10:30")
        .args([
            "render",
            project_path.to_str().unwrap(),
            "--ambient",
            "--software",
            "--size",
            "64x36",
            "--out",
            ambient_dir.to_str().unwrap(),
        ])
        .assert()
        .success();
    let img = image::open(ambient_dir.join("left.png")).unwrap();
    assert_eq!((img.width(), img.height()), (64, 36));

    // 5. icon
    let ico_path = dir.path().join("nested").join("lumap.ico");
    lumap()
        .args(["icon", ico_path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("lumap.ico"));
    let ico_bytes = std::fs::read(&ico_path).unwrap();
    assert!(ico_bytes.starts_with(&[0, 0, 1, 0]));
}
