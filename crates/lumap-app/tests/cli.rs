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
        .stdout(predicate::str::contains("0 errors"));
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
                .and(predicate::str::contains("2 errors")),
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
        .success()
        .stdout(predicate::str::contains("kept what it held before in"));
    assert!(std::fs::read_to_string(&legacy)
        .unwrap()
        .contains("schema_version = 2"));
    // The old form is an earlier version of the show, under the line that says so.
    let kept: Vec<String> = std::fs::read_dir(dir.path().join("old.toml.history"))
        .unwrap()
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
        .filter(|text| text.ends_with("\n[[outputs]]\nid = \"a\"\nsize = [640, 360]\n"))
        .collect();
    assert_eq!(kept.len(), 1);
}

/// A hand-edited show: a GO guard past its longest and a picture of yours under the made
/// show's prefix.
const HAND_EDITED: &str = r#"
schema_version = 2
name = "hand edited"
go_guard = 8.0

[[outputs]]
id = "o"
width = 640
height = 360

[[sources]]
id = "show-intro"
kind = "image"
path = "show-intro.png"

[[surfaces]]
id = "wall"
output = "o"
source = "show-intro"
"#;

#[test]
fn validate_and_migrate_say_what_opening_puts_right() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("edited.lumap.toml");
    std::fs::write(&path, HAND_EDITED).unwrap();
    // Validate: the repairs are warnings, the file still passes (lumap opens it and says so).
    lumap()
        .args(["validate", path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("warning: The GO guard was 8")
                .and(predicate::str::contains("held to 5"))
                .and(predicate::str::contains("warning: Your content show-intro"))
                .and(predicate::str::contains("0 errors")),
        );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), HAND_EDITED);
    // Migrate writes the repaired file and says each repair it wrote.
    let out = dir.path().join("fixed.lumap.toml");
    lumap()
        .args([
            "migrate",
            path.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("The GO guard was 8")
                .and(predicate::str::contains("my-show-intro"))
                .and(predicate::str::contains("wrote")),
        );
    let fixed = std::fs::read_to_string(&out).unwrap();
    assert!(fixed.contains("go_guard = 5"), "{fixed}");
    assert!(fixed.contains("source = \"my-show-intro\""), "{fixed}");
    // A file that needs nothing says nothing more than before.
    lumap()
        .args(["validate", out.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("warning: The GO guard").not());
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

/// A solid marked with soft-light settings in the show file (`[solid_light.<id>]`) renders
/// warm with a dark soft edge, as the editor draws it, not as a plain flat white.
#[test]
fn render_draws_a_solid_with_its_soft_light_settings() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lamp.lumap.toml");
    std::fs::write(
        &path,
        "schema_version = 1\n\
         name = \"Lamp\"\n\n\
         [[sources]]\nid = \"lamp\"\nkind = \"solid\"\ncolor = [1.0, 1.0, 1.0, 1.0]\n\n\
         [[outputs]]\nid = \"main\"\nwidth = 320\nheight = 180\n\n\
         [[surfaces]]\nid = \"wall\"\noutput = \"main\"\nsource = \"lamp\"\n\n\
         [solid_light.lamp]\nwarmth_k = 2400.0\nsoft_edge_pct = 20.0\n",
    )
    .unwrap();
    let out = dir.path().join("lamp.png");
    lumap()
        .args([
            "render",
            path.to_str().unwrap(),
            "--software",
            "--out",
            out.to_str().unwrap(),
        ])
        .assert()
        .success();
    let img = image::open(&out).unwrap().to_rgba8();
    let (w, h) = img.dimensions();
    let corner = img.get_pixel(0, 0).0;
    let centre = img.get_pixel(w / 2, h / 2).0;
    // The soft edge fades to black at the border; a flat white solid is white there.
    assert!(
        corner[0] < 60 && corner[1] < 60 && corner[2] < 60,
        "the corner should be dark, got {corner:?}"
    );
    // 2400 K is warm: more red than blue in the middle, where a flat white is even.
    assert!(
        centre[0] > 200 && i32::from(centre[0]) - i32::from(centre[2]) > 40,
        "the middle should be warm white, got {centre:?}"
    );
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
fn a_binary_built_for_the_tests_says_so_in_its_version() {
    // `cargo test` builds this binary with the test sandbox on (lumap-app's dev-dependencies):
    // the installer's smoke test and the macOS check refuse a binary that says this.
    lumap()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("(test sandbox)"));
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
    let script =
        std::fs::read_to_string(kit_dir.join("touchdesigner/lumap_touchdesigner.py")).unwrap();
    assert!(!script.contains("\nKIT = \"\"\n"), "it knows its folder");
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

/// One JSON log line of a made-up run.
fn log_line(ms: u64, level: &str, event: &str, msg: &str, more: &str) -> String {
    format!(
        "{{\"t\":\"2026-12-20T03:20:{:02}.{:03}Z\",\"run\":\"r\",\"ms\":{ms},\"frame\":{},\
         \"level\":\"{level}\",\"part\":\"lumap::flight\",\"thread\":\"main\",\
         \"event\":\"{event}\",\"msg\":\"{msg}\"{more}}}",
        ms / 1000,
        ms % 1000,
        ms / 16
    )
}

/// A made-up run of the app: its start, a heartbeat a second for `seconds`, then `tail`.
fn write_run(dir: &Path, id: &str, seconds: u64, tail: &[String]) {
    let mut lines = vec![log_line(
        5,
        "INFO",
        "run.started",
        "lumap 0.16.0 (editor)",
        ",\"version\":\"0.16.0\",\"kind\":\"editor\",\"cpus\":8,\"memory_mb\":16000",
    )];
    for s in 1..=seconds {
        lines.push(log_line(
            s * 1000,
            "INFO",
            "heartbeat",
            "60 frames",
            ",\"frames\":60,\"frame_ms\":16.6,\"cpu\":6.0,\"others_cpu\":8.0,\"mem_mb\":400,\
             \"free_mb\":9000,\"missed\":0,\"missed_by\":\"\",\"stuck_part\":\"\"",
        ));
    }
    lines.extend_from_slice(tail);
    std::fs::write(dir.join(format!("lumap-{id}.jsonl")), lines.join("\n")).unwrap();
    std::fs::write(dir.join(format!("lumap-{id}.log")), "text\n").unwrap();
}

fn logs(dir: &Path) -> Command {
    let mut c = lumap();
    c.env("LUMAP_LOG_DIR", dir).arg("logs");
    c
}

#[test]
#[allow(clippy::too_many_lines)]
fn logs_why_says_how_each_kind_of_run_ended() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    logs(dir)
        .arg("why")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("no lumap logs in"));
    write_run(
        dir,
        "20261220-010000-1",
        5,
        &[log_line(
            5500,
            "INFO",
            "run.ended",
            "lumap ended",
            ",\"ok\":true",
        )],
    );
    write_run(
        dir,
        "20261220-020000-2",
        5,
        &[log_line(
            5300,
            "ERROR",
            "run.panic",
            "thread 'main' panicked: boom",
            ",\"panicked_thread\":\"main\",\"place\":\"frame.rs:9\"",
        )],
    );
    write_run(
        dir,
        "20261220-030000-3",
        5,
        &[
            log_line(
                7000,
                "ERROR",
                "run.hang",
                "lumap has stood still for 2.0 s in the panels",
                ",\"for_ms\":2000,\"threads\":\"content: waiting for work (2.0 s)\"",
            )
            .replace("\"part\":\"lumap::flight\"", "\"part\":\"the panels\""),
            log_line(
                40_000,
                "INFO",
                "heartbeat",
                "0 frames",
                ",\"frames\":0,\"cpu\":0.2,\"others_cpu\":3.0,\"stuck_part\":\"the panels\"",
            ),
        ],
    );
    write_run(dir, "20261220-040000-4", 9, &[]);
    let why = |run: &str| {
        let out = logs(dir).args(["why", "--run", run]).assert().success();
        String::from_utf8(out.get_output().stdout.clone()).unwrap()
    };
    let clean = why("20261220-010000-1");
    assert!(
        clean.starts_with("Run 20261220-010000-1: ended cleanly"),
        "{clean}"
    );
    let panic = why("020000-2");
    assert!(panic.contains("crashed (a panic)"), "{panic}");
    assert!(
        panic.contains("thread 'main' panicked at frame.rs:9"),
        "{panic}"
    );
    let hang = why("030000-3");
    assert!(hang.contains("hung, then was killed"), "{hang}");
    assert!(hang.contains("stood still in the panels"), "{hang}");
    assert!(hang.contains("it never came back"), "{hang}");
    assert!(hang.contains("content: waiting for work"), "{hang}");
    // The last run of the app is the default, with or without --last.
    for args in [vec!["why"], vec!["why", "--last"]] {
        logs(dir)
            .args(args)
            .assert()
            .success()
            .stdout(predicate::str::contains(
                "Run 20261220-040000-4: was killed or lost power",
            ))
            .stdout(predicate::str::contains("What this file cannot tell"));
    }
    let json = logs(dir).args(["why", "--json"]).assert().success();
    let verdict: serde_json::Value = serde_json::from_slice(&json.get_output().stdout).unwrap();
    assert_eq!(verdict["ending"], "killed");
    assert_eq!(verdict["run"], "20261220-040000-4");
    assert_eq!(verdict["load_at_end"]["heartbeats"], 9);
    logs(dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "20261220-010000-1  editor   ended cleanly",
        ))
        .stdout(predicate::str::contains("crashed (a panic)"))
        .stdout(predicate::str::contains("hung, then was killed"));
    // Reading the logs leaves no run of its own behind.
    let files = std::fs::read_dir(dir).unwrap().count();
    assert_eq!(files, 8, "four runs, two files each");
    logs(dir)
        .args(["why", "--run", "nope"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("lumap logs list"));
}

#[test]
fn a_run_writes_both_logs_and_a_report_is_saved_from_them() {
    let dir = tempfile::tempdir().unwrap();
    let logs_dir = dir.path().join("logs");
    let show = dir.path().join("demo.lumap.toml");
    // Any command is a run: it leaves a text file and a JSON file, and no marker when it
    // ended the way it should.
    lumap()
        .env("LUMAP_LOG_DIR", &logs_dir)
        .args(["new", show.to_str().unwrap()])
        .assert()
        .success();
    let mut names: Vec<String> = std::fs::read_dir(&logs_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names.len(), 2, "{names:?}");
    let extension = |name: &str| {
        Path::new(name)
            .extension()
            .map(|e| e.to_string_lossy().into_owned())
    };
    assert_eq!(extension(&names[0]).as_deref(), Some("jsonl"), "{names:?}");
    assert_eq!(extension(&names[1]).as_deref(), Some("log"), "{names:?}");
    let json = std::fs::read_to_string(logs_dir.join(&names[0])).unwrap();
    let events: Vec<serde_json::Value> = json
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(events[0]["event"], "run.started");
    assert_eq!(events[0]["kind"], "new");
    assert_eq!(events[0]["version"], env!("CARGO_PKG_VERSION"));
    let last = events.last().unwrap();
    assert_eq!(last["event"], "run.ended");
    assert_eq!(last["ok"], true);
    for field in [
        "t", "run", "ms", "frame", "level", "part", "thread", "event", "msg",
    ] {
        assert!(events.iter().all(|e| e.get(field).is_some()), "{field}");
    }
    assert!(
        !json.contains(dir.path().to_str().unwrap()),
        "no whole path in the log"
    );
    let out = dir.path().join("out");
    logs(&logs_dir)
        .args(["report", "--out", out.to_str().unwrap()])
        .env("LUMAP_CONFIG_DIR", dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("lumap-report-"));
    let report = std::fs::read_dir(&out)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(report.join("verdict.txt").exists());
    assert!(report.join("READ-ME.txt").exists());
    let verdict = std::fs::read_to_string(report.join("verdict.txt")).unwrap();
    assert!(verdict.contains("ended cleanly"), "{verdict}");
}

/// An editor that is open holds the one-lumap lock beside the settings; the headless commands
/// never ask for it, so a script or a render runs beside an open editor.
#[test]
fn the_headless_commands_run_while_an_editor_holds_the_lock() {
    let config = lumap_session::folders::sandbox_root().join("one-lumap-cli");
    let open_editor = lumap_session::folders::hold_lock(&config.join("lumap.lock")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.lumap.toml");
    let with_config = |args: &[&str]| {
        let mut c = lumap();
        c.env("LUMAP_CONFIG_DIR", &config).args(args);
        c
    };
    with_config(&["new", path.to_str().unwrap()])
        .assert()
        .success();
    with_config(&["validate", path.to_str().unwrap()])
        .assert()
        .success();
    with_config(&["migrate", path.to_str().unwrap()])
        .assert()
        .success();
    with_config(&["looks"]).assert().success();
    drop(open_editor);
}

/// A scan folder at `at`, its files saying `what`.
fn plant_scan(at: &Path, what: &str) {
    std::fs::create_dir_all(at.join("captures")).unwrap();
    std::fs::write(at.join("scan.toml"), what).unwrap();
    std::fs::write(at.join("captures").join("one.png"), what.repeat(50)).unwrap();
}

/// `lumap scans --clean` lists only what nothing names and changes nothing; `--yes` moves it
/// whole into `.lumap-removed/`, never while an editor is open, and a file beside the show that does
/// not read refuses.
#[test]
fn scans_clean_lists_by_default_and_moves_only_with_yes() {
    let config = lumap_session::folders::sandbox_root().join("scans-clean-cli");
    let dir = tempfile::tempdir().unwrap();
    let show = demo(dir.path());
    let text = std::fs::read_to_string(&show).unwrap();
    // The demo's first projector is `left`: point it at its scan folder.
    let named = text.replacen(
        "id = \"left\"",
        "id = \"left\"\nscan = \"demo.scan/left\"",
        1,
    );
    assert_ne!(named, text);
    std::fs::write(&show, named).unwrap();
    let root = dir.path().join("demo.scan");
    plant_scan(&root.join("left"), "in use");
    let old = root.join("left.take-old");
    plant_scan(&old, "left behind");
    let bytes = std::fs::read(old.join("captures").join("one.png")).unwrap();
    let scans = |args: &[&str]| {
        let mut c = lumap();
        c.env("LUMAP_CONFIG_DIR", &config)
            .arg("scans")
            .arg("--clean")
            .arg(&show)
            .args(args);
        c
    };
    scans(&[]).assert().success().stdout(
        predicate::str::contains("left.take-old (")
            .and(predicate::str::contains("Nothing was moved"))
            .and(predicate::str::contains("left (").not()),
    );
    assert!(old.join("scan.toml").is_file());
    assert!(!root.join(".lumap-removed").exists());

    // An open editor holds the lock: --yes moves nothing.
    let open_editor = lumap_session::folders::hold_lock(&config.join("lumap.lock")).unwrap();
    scans(&["--yes"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("lumap is open"));
    drop(open_editor);
    assert!(old.join("scan.toml").is_file());

    // A file beside the show that does not read: nothing is listed or moved.
    let odd = dir.path().join("demo.lumap");
    std::fs::write(&odd, "not a show {").unwrap();
    scans(&["--yes"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("cannot read it"));
    assert!(old.join("scan.toml").is_file());
    std::fs::remove_file(&odd).unwrap();

    scans(&["--yes"])
        .assert()
        .success()
        .stdout(predicate::str::contains("30 days"));
    assert!(!old.exists());
    assert!(root.join("left").join("scan.toml").is_file());
    let holds: Vec<_> = std::fs::read_dir(root.join(".lumap-removed"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(holds.len(), 1);
    let moved = holds[0]
        .join("left.take-old")
        .join("captures")
        .join("one.png");
    assert_eq!(std::fs::read(moved).unwrap(), bytes);
    // A folder given in place of the show's file is said to be one.
    lumap()
        .env("LUMAP_CONFIG_DIR", &config)
        .args(["scans", "--clean"])
        .arg(dir.path())
        .assert()
        .code(2)
        .stderr(predicate::str::contains("is a folder"));
}

/// A show in `dir` whose projector `left` has its scan in `demo.scan/left`, planted, beside a
/// scan nothing names; returns the show and its scan folder.
fn show_with_unused_scan(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    std::fs::create_dir_all(dir).unwrap();
    let show = demo(dir);
    let text = std::fs::read_to_string(&show).unwrap();
    let named = text.replacen(
        "id = \"left\"",
        "id = \"left\"\nscan = \"demo.scan/left\"",
        1,
    );
    std::fs::write(&show, named).unwrap();
    let root = dir.join("demo.scan");
    plant_scan(&root.join("left"), "in use");
    plant_scan(&root.join("left.take-old"), "left behind");
    (show, root)
}

/// `--yes` only moves: a scan removed long ago stays until `--delete-old`, which deletes it and
/// nothing else; the listing says it cannot be undone and what lumap cannot see.
#[test]
fn scans_clean_yes_never_deletes_and_delete_old_does() {
    let config = lumap_session::folders::sandbox_root().join("scans-clean-old-cli");
    let dir = tempfile::tempdir().unwrap();
    let (show, root) = show_with_unused_scan(dir.path());
    // A scan lumap moved away in November 2023, long past its 30 days.
    let hold = root
        .join(".lumap-removed")
        .join("1700000000-left.take-gone");
    plant_scan(&hold.join("left.take-gone"), "removed long ago");
    std::fs::write(
        hold.join("removed-by-lumap.toml"),
        "by = \"lumap\"\nmoved_at = 1700000000\nname = \"left.take-gone\"\nfrom = \"left.take-gone\"\n",
    )
    .unwrap();
    let scans = |args: &[&str]| {
        let mut c = lumap();
        c.env("LUMAP_CONFIG_DIR", &config)
            .args(["scans", "--clean"])
            .arg(&show)
            .args(args);
        c
    };
    scans(&[]).assert().success().stdout(
        predicate::str::contains("left.take-gone (")
            .and(predicate::str::contains("--delete-old"))
            .and(predicate::str::contains("cannot be undone"))
            .and(predicate::str::contains("another settings folder")),
    );
    assert!(hold.join("left.take-gone").join("scan.toml").is_file());

    scans(&["--yes"]).assert().success();
    assert!(!root.join("left.take-old").exists(), "--yes moved nothing");
    assert!(
        hold.join("left.take-gone").join("scan.toml").is_file(),
        "--yes deleted a scan removed long ago"
    );

    scans(&["--delete-old"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Deleted 1 scan"));
    assert!(!hold.exists());
    let left: Vec<_> = std::fs::read_dir(root.join(".lumap-removed"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(left.len(), 1, "the scan moved by --yes stays");
    assert!(left[0].join("left.take-old").join("scan.toml").is_file());
}

/// The setlist saved last counts: a show in another folder it names keeps a scan here, and a
/// saved setlist that does not read refuses.
#[test]
fn scans_clean_reads_the_saved_setlist() {
    let config = lumap_session::folders::sandbox_root().join("scans-clean-setlist-cli");
    let dir = tempfile::tempdir().unwrap();
    let (show, root) = show_with_unused_scan(&dir.path().join("here"));
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let other = demo(&elsewhere);
    let text = std::fs::read_to_string(&other).unwrap();
    let full = root.join("left.take-old");
    let named = text.replacen(
        "id = \"left\"",
        &format!("id = \"left\"\nscan = '{}'", full.display()),
        1,
    );
    std::fs::write(&other, named).unwrap();
    let setlists = dir.path().join("setlists");
    std::fs::create_dir_all(&setlists).unwrap();
    let setlist = setlists.join("tonight.lumap-setlist.toml");
    std::fs::write(
        &setlist,
        format!("[[entries]]\npath = '{}'\n", other.display()),
    )
    .unwrap();
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("settings.toml"),
        format!("last_setlist = '{}'\n", setlist.display()),
    )
    .unwrap();
    let scans = || {
        let mut c = lumap();
        c.env("LUMAP_CONFIG_DIR", &config)
            .args(["scans", "--clean", "--yes"])
            .arg(&show);
        c
    };
    scans()
        .assert()
        .success()
        .stdout(predicate::str::contains("left.take-old (").not());
    assert!(
        full.join("scan.toml").is_file(),
        "a scan the setlist's show names moved"
    );

    std::fs::write(&setlist, "not a setlist {").unwrap();
    scans()
        .assert()
        .code(2)
        .stderr(predicate::str::contains("does not read"));
    assert!(full.join("scan.toml").is_file());
}
