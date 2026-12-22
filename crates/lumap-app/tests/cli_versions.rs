//! What a command writes over in place is kept as an earlier version of the show.

#![allow(clippy::unwrap_used)]

use assert_cmd::Command;

fn lumap() -> Command {
    Command::cargo_bin("lumap").unwrap()
}

/// `new --force` and `import-mapping` write over a show, and what it held is an earlier version.
#[test]
fn what_a_command_writes_over_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.lumap.toml");
    let map = dir.path().join("room.lumap-map.toml");
    let (show, room) = (path.to_str().unwrap(), map.to_str().unwrap());
    lumap().args(["new", show]).assert().success();
    lumap()
        .args(["export-mapping", show, "--out", room, "--no-scans"])
        .assert()
        .success();
    let demo = std::fs::read_to_string(&path).unwrap();
    for (mine, args) in [
        ("# mine, one\n", vec!["new", show, "--force"]),
        ("# mine, two\n", vec!["import-mapping", show, room]),
    ] {
        std::fs::write(&path, format!("{demo}{mine}")).unwrap();
        lumap().args(&args).assert().success();
        let kept = std::fs::read_dir(dir.path().join("demo.lumap.toml.history"))
            .unwrap()
            .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
            .filter(|text| text.ends_with(mine));
        assert_eq!(kept.count(), 1, "{args:?}");
    }
}
