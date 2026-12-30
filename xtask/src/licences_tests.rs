use super::*;

fn temp_dir(_label: &str) -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn make_pkg(
    id: &str,
    name: &str,
    version: &str,
    license: Option<&str>,
    license_file: Option<&str>,
    manifest_dir: &Path,
) -> Package {
    Package {
        id: id.to_string(),
        name: name.to_string(),
        version: version.to_string(),
        license: license.map(str::to_string),
        license_file: license_file.map(str::to_string),
        manifest_path: manifest_dir.join("Cargo.toml"),
        authors: vec!["Test Author <test@example.com>".to_string()],
        repository: Some("https://example.com/repo".to_string()),
    }
}

fn dep(pkg: &str, kind: Option<&str>) -> NodeDep {
    NodeDep {
        pkg: pkg.to_string(),
        dep_kinds: vec![DepKind {
            kind: kind.map(str::to_string),
        }],
    }
}

#[test]
fn windows_release_graph_includes_required_crates_and_excludes_dev_and_build() {
    let text = generate_for_workspace(&crate::root()).unwrap();

    for expected in [
        "Crate: egui ",
        "Crate: wgpu ",
        "Crate: tract-onnx ",
        "Crate: tract-core ",
        "Crate: tract-linalg ",
        "Crate: spout2-rs ",
        "Crate: spout2-sys ",
        "Lynn Jarvis",
    ] {
        assert!(
            text.contains(expected),
            "generated THIRD-PARTY-LICENCES.txt missing {expected:?}"
        );
    }

    for excluded in [
        "Crate: egui_kittest ",
        "Crate: proptest ",
        "Crate: assert_cmd ",
        "Crate: cc ",
        "Crate: autocfg ",
        "Crate: lumap-app ",
        "Crate: lumap-core ",
    ] {
        assert!(
            !text.contains(excluded),
            "generated THIRD-PARTY-LICENCES.txt unexpectedly included {excluded:?}"
        );
    }
}

#[test]
fn synthetic_crate_without_licence_file_or_spdx_fails_with_crate_name() {
    let root = temp_dir("missing-none");
    let root = root.path();
    let app_dir = root.join("app");
    let bad_dir = root.join("mystery");
    std::fs::create_dir_all(&app_dir).unwrap();
    std::fs::create_dir_all(&bad_dir).unwrap();
    std::fs::write(
        bad_dir.join("Cargo.toml"),
        "[package]\nname = \"mystery-unlicensed-crate\"\n",
    )
    .unwrap();

    let metadata = Metadata {
        packages: vec![
            make_pkg("app-id", "lumap-app", "0.16.0", None, None, &app_dir),
            make_pkg(
                "bad-id",
                "mystery-unlicensed-crate",
                "0.1.2",
                None,
                None,
                &bad_dir,
            ),
        ],
        workspace_members: vec!["app-id".to_string()],
        resolve: Resolve {
            nodes: vec![
                ResolveNode {
                    id: "app-id".to_string(),
                    deps: vec![dep("bad-id", None)],
                },
                ResolveNode {
                    id: "bad-id".to_string(),
                    deps: vec![],
                },
            ],
        },
    };

    let err = render_from_metadata(&metadata, "APACHE-TEXT").unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("mystery-unlicensed-crate"),
        "expected error to name offending crate, got: {msg}"
    );
}

#[test]
fn synthetic_crate_with_unacceptable_spdx_and_no_file_fails_with_crate_name() {
    let root = temp_dir("bad-spdx");
    let root = root.path();
    let app_dir = root.join("app");
    let bad_dir = root.join("copyleft");
    std::fs::create_dir_all(&app_dir).unwrap();
    std::fs::create_dir_all(&bad_dir).unwrap();

    for (crate_name, expr) in [
        ("proprietary-widget", "Proprietary"),
        ("copyleft-only", "GPL-3.0-only"),
    ] {
        let metadata = Metadata {
            packages: vec![
                make_pkg("app-id", "lumap-app", "0.16.0", None, None, &app_dir),
                make_pkg("bad-id", crate_name, "1.0.0", Some(expr), None, &bad_dir),
            ],
            workspace_members: vec!["app-id".to_string()],
            resolve: Resolve {
                nodes: vec![
                    ResolveNode {
                        id: "app-id".to_string(),
                        deps: vec![dep("bad-id", None)],
                    },
                    ResolveNode {
                        id: "bad-id".to_string(),
                        deps: vec![],
                    },
                ],
            },
        };
        let err = render_from_metadata(&metadata, "APACHE-TEXT").unwrap_err();
        let msg = format!("{err:#}");
        assert!(
            msg.contains(crate_name),
            "expected error for {expr} to name {crate_name}, got: {msg}"
        );
    }
}

#[test]
fn synthetic_crate_with_missing_declared_license_file_fails_with_crate_name() {
    let root = temp_dir("missing-declared-file");
    let root = root.path();
    let app_dir = root.join("app");
    let bad_dir = root.join("declared");
    std::fs::create_dir_all(&app_dir).unwrap();
    std::fs::create_dir_all(&bad_dir).unwrap();

    let metadata = Metadata {
        packages: vec![
            make_pkg("app-id", "lumap-app", "0.16.0", None, None, &app_dir),
            make_pkg(
                "bad-id",
                "broken-license-file-crate",
                "2.3.4",
                Some("MIT"),
                Some("NO-SUCH-LICENSE.txt"),
                &bad_dir,
            ),
        ],
        workspace_members: vec!["app-id".to_string()],
        resolve: Resolve {
            nodes: vec![
                ResolveNode {
                    id: "app-id".to_string(),
                    deps: vec![dep("bad-id", None)],
                },
                ResolveNode {
                    id: "bad-id".to_string(),
                    deps: vec![],
                },
            ],
        },
    };

    let err = render_from_metadata(&metadata, "APACHE-TEXT").unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("broken-license-file-crate"),
        "expected error to name offending crate, got: {msg}"
    );
}

#[test]
fn synthetic_graph_excludes_dev_and_build_and_filters_gpl_on_or_dual_license() {
    let root = temp_dir("filter-graph");
    let root = root.path();
    let app_dir = root.join("app");
    let dual_dir = root.join("dual");
    let nested_dir = root.join("nested");
    let dev_dir = root.join("dev_only");
    let build_dir = root.join("build_only");
    for d in [&app_dir, &dual_dir, &nested_dir, &dev_dir, &build_dir] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(
        dual_dir.join("LICENSE-APACHE"),
        "Permissive Apache notice.\n",
    )
    .unwrap();
    std::fs::write(
        dual_dir.join("LICENSE-GPLv2"),
        "GPLv2 notice should be skipped.\n",
    )
    .unwrap();
    std::fs::create_dir_all(nested_dir.join("vendor/sdk")).unwrap();
    std::fs::write(
        nested_dir.join("vendor/sdk/LICENSE"),
        "Copyright (c) Nested SDK Author\n",
    )
    .unwrap();

    let metadata = Metadata {
        packages: vec![
            make_pkg("app-id", "lumap-app", "0.16.0", None, None, &app_dir),
            make_pkg(
                "dual-id",
                "dual-permissive",
                "1.0.0",
                Some("Apache-2.0 OR GPL-2.0-only"),
                None,
                &dual_dir,
            ),
            make_pkg(
                "nested-id",
                "nested-vendor-sdk",
                "0.5.0",
                Some("BSD-2-Clause"),
                None,
                &nested_dir,
            ),
            make_pkg("dev-id", "dev-unlicensed", "0.1.0", None, None, &dev_dir),
            make_pkg(
                "build-id",
                "build-unlicensed",
                "0.1.0",
                None,
                None,
                &build_dir,
            ),
        ],
        workspace_members: vec!["app-id".to_string()],
        resolve: Resolve {
            nodes: vec![
                ResolveNode {
                    id: "app-id".to_string(),
                    deps: vec![
                        dep("dual-id", None),
                        dep("nested-id", None),
                        dep("dev-id", Some("dev")),
                        dep("build-id", Some("build")),
                    ],
                },
                ResolveNode {
                    id: "dual-id".to_string(),
                    deps: vec![],
                },
                ResolveNode {
                    id: "nested-id".to_string(),
                    deps: vec![],
                },
                ResolveNode {
                    id: "dev-id".to_string(),
                    deps: vec![],
                },
                ResolveNode {
                    id: "build-id".to_string(),
                    deps: vec![],
                },
            ],
        },
    };

    let text = render_from_metadata(&metadata, "APACHE-TEXT").unwrap();

    assert!(text.contains("Crate: dual-permissive 1.0.0"));
    assert!(text.contains("Permissive Apache notice."));
    assert!(!text.contains("GPLv2 notice should be skipped."));
    assert!(text.contains("Crate: nested-vendor-sdk 0.5.0"));
    assert!(text.contains("Nested SDK Author"));
    assert!(!text.contains("dev-unlicensed"));
    assert!(!text.contains("build-unlicensed"));
}

#[test]
fn spdx_fallback_parses_expressions_and_rejects_unknown_branches() {
    let chosen = choose_spdx_fallback("(MIT OR Apache-2.0) AND Zlib", "APACHE-BODY").unwrap();
    assert_eq!(chosen.len(), 2);
    assert_eq!(chosen[0].0, "MIT");
    assert_eq!(chosen[1].0, "Zlib");

    let slash = choose_spdx_fallback("Apache-2.0/MIT", "APACHE-BODY").unwrap();
    assert_eq!(slash[0].0, "Apache-2.0");
    assert_eq!(slash[0].1, "APACHE-BODY");

    let or_with_exc = choose_spdx_fallback(
        "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT",
        "APACHE-BODY",
    )
    .unwrap();
    assert_eq!(or_with_exc[0].0, "Apache-2.0");

    assert!(choose_spdx_fallback("MIT AND Custom-Unknown", "APACHE-BODY").is_err());
    assert!(choose_spdx_fallback("(", "APACHE-BODY").is_err());
}

#[test]
fn notice_files_are_collected_and_filter_or_gpl_uses_ast() {
    let dir = temp_dir("notice-and-gpl");
    let root = dir.path();
    std::fs::write(root.join("LICENSE-APACHE"), "Apache text\n").unwrap();
    std::fs::write(root.join("NOTICE"), "Apache notice\n").unwrap();
    std::fs::write(root.join("NOTICE.txt"), "Notice txt\n").unwrap();
    std::fs::write(root.join("NOTICE.md"), "Notice md\n").unwrap();
    std::fs::write(root.join("LICENSE-GPL-2.0"), "GPL text\n").unwrap();

    assert!(is_root_licence_file(&root.join("NOTICE")));
    assert!(is_root_licence_file(&root.join("NOTICE.txt")));
    assert!(is_root_licence_file(&root.join("NOTICE.md")));
    assert!(is_nested_licence_file(&root.join("NOTICE.txt")));
    assert!(!is_root_licence_file(&root.join("NOTICE.rs")));

    let all = vec![
        root.join("LICENSE-APACHE"),
        root.join("NOTICE"),
        root.join("LICENSE-GPL-2.0"),
    ];
    // MIT OR GPL-2.0 lets lumap pick the permissive branch, so GPL file is skipped.
    let or_filtered = filter_or_gpl(Some("MIT OR GPL-2.0"), all.clone());
    assert_eq!(or_filtered.len(), 2);
    assert!(!or_filtered
        .iter()
        .any(|p| p.file_name().unwrap() == "LICENSE-GPL-2.0"));

    // (MIT OR Apache-2.0) AND GPL-2.0 requires GPL, so the GPL file is kept.
    let and_kept = filter_or_gpl(Some("(MIT OR Apache-2.0) AND GPL-2.0"), all);
    assert_eq!(and_kept.len(), 3);
    assert!(and_kept
        .iter()
        .any(|p| p.file_name().unwrap() == "LICENSE-GPL-2.0"));
}
