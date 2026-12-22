//! Tests of the coverage gate, on literal reports.
#![allow(clippy::unwrap_used)]

use super::*;

fn file(path: &str, lines: (u64, u64), branches: (u64, u64)) -> String {
    format!(
        r#"{{"filename":"{path}","summary":{{"lines":{{"count":{},"covered":{}}},"regions":{{"count":2,"covered":2}},"branches":{{"count":{},"covered":{}}}}}}}"#,
        lines.0, lines.1, branches.0, branches.1
    )
}

fn report(files: &[String]) -> String {
    format!(r#"{{"data":[{{"files":[{}]}}]}}"#, files.join(","))
}

#[test]
fn relative_paths() {
    assert_eq!(
        relative(r"C:\w\lumap\crates\lumap-core\src\geom.rs"),
        "crates/lumap-core/src/geom.rs"
    );
    assert_eq!(relative("/w/xtask/src/main.rs"), "xtask/src/main.rs");
    assert_eq!(relative("/a/crates/x/crates/y.rs"), "crates/y.rs");
    assert_eq!(relative("/elsewhere/a.rs"), "/elsewhere/a.rs");
}

#[test]
fn full_and_partial_files() {
    let json = report(&[
        file("/w/crates/a/src/full.rs", (10, 10), (0, 0)),
        file("/w/crates/a/src/gap.rs", (10, 9), (4, 3)),
    ]);
    let files = parse(&json).unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(
        files[0].regions,
        Metric {
            count: 2,
            covered: 2
        }
    );
    assert_eq!(
        totals(&files).0,
        Metric {
            count: 20,
            covered: 19
        }
    );
    assert!(problems(&files).iter().any(|p| p.contains("incomplete")));
    assert!(check_against(&json, &Sources::new()).is_err());
}

#[test]
fn gate_preserves_measured_main_baseline_and_rejects_regressions() {
    fn measured(lines: (u64, u64), regions: (u64, u64)) -> Vec<FileCoverage> {
        vec![FileCoverage {
            path: "crates/a/src/code.rs".into(),
            lines: Metric {
                covered: lines.0,
                count: lines.1,
            },
            regions: Metric {
                covered: regions.0,
                count: regions.1,
            },
            branches: Metric {
                covered: 0,
                count: 0,
            },
            segments: None,
        }]
    }
    // The report the floors were read from passes.
    let baseline = measured((301_399, 346_804), (512_043, 586_073));
    assert!(problems(&baseline).is_empty(), "{:?}", problems(&baseline));
    // 83.6 % of lines.
    assert!(problems(&measured((290_000, 346_804), (512_043, 586_073)))
        .iter()
        .any(|p| p.starts_with("lines:")));
    // 83.6 % of regions.
    assert!(problems(&measured((301_399, 346_804), (490_000, 586_073)))
        .iter()
        .any(|p| p.starts_with("regions:")));
    // 87.0 % of too few lines.
    assert!(problems(&measured((261_000, 300_000), (512_043, 586_073)))
        .iter()
        .any(|p| p.starts_with("incomplete")));
}

#[test]
fn missing_fields_and_bad_input() {
    let files = parse(r#"{"data":[{"files":[{"summary":{}}]}]}"#).unwrap();
    assert_eq!(files[0].path, "");
    assert_eq!(
        files[0].lines,
        Metric {
            count: 0,
            covered: 0
        }
    );
    assert!(parse("not json").is_err());
    assert!(parse("{}").is_err());
}

#[test]
fn stale_exclusions_are_reported() {
    let errors = problems(&[]);
    // An empty report also fails the completeness and coverage baselines.
    // Only count the stale-exclusion diagnostics for this assertion.
    let stale = errors
        .iter()
        .filter(|error| error.ends_with(": excluded but not in the report"))
        .count();
    assert_eq!(stale, EXCLUDED.len());
    assert!(errors
        .iter()
        .any(|error| error.starts_with("incomplete report:")));
}

#[test]
fn per_crate_floors_reject_single_crate_regression() {
    let mk = |path: &str, covered: u64, count: u64| FileCoverage {
        path: path.into(),
        lines: Metric { count, covered },
        regions: Metric {
            count: 10_000,
            covered: 9_000,
        },
        branches: Metric {
            count: 0,
            covered: 0,
        },
        segments: None,
    };
    // 350,000 lines in all; 314,000 covered (89.7 %).
    let passing = vec![
        mk("crates/lumap-core/src/lib.rs", 49_000, 50_000),
        mk("crates/lumap-vision/src/lib.rs", 40_000, 50_000),
        mk("crates/lumap-sources/src/lib.rs", 45_000, 50_000),
        mk("crates/lumap-control/src/lib.rs", 45_000, 50_000),
        mk("crates/lumap-render/src/lib.rs", 45_000, 50_000),
        mk("crates/lumap-session/src/lib.rs", 45_000, 50_000),
        mk("crates/lumap-app/src/lib.rs", 45_000, 50_000),
    ];
    assert!(problems(&passing).is_empty(), "{:?}", problems(&passing));
    assert_eq!(bps(crate_lines(&passing, "lumap-core")), 9_800);
    assert_eq!(bps(crate_lines(&passing, "lumap-nobody")), 0);

    let mut regressed = passing;
    regressed[1].lines.covered = 32_500; // 65% < 70% lumap-vision floor, while workspace stays 306,500/350,000 = 87.6% >= 85%
    let errs = problems(&regressed);
    assert!(
        errs.iter().any(|e| e.starts_with("lumap-vision:")),
        "expected lumap-vision floor error, got {errs:?}"
    );
}

/// A file whose line n ran `runs[n]` times (`None`: no code on it), as llvm-cov writes it.
fn segments_of(runs: &[Option<u64>]) -> String {
    let mut rows = Vec::new();
    for (i, run) in runs.iter().enumerate() {
        if let Some(count) = run {
            rows.push(format!("[{},5,{count},true,true,false]", i + 1));
            rows.push(format!("[{},40,0,false,false,false]", i + 1));
        }
    }
    rows.join(",")
}

fn traced(path: &str, runs: &[Option<u64>]) -> String {
    format!(
        r#"{{"filename":"/w/{path}","segments":[{}],"summary":{{}}}}"#,
        segments_of(runs)
    )
}

fn sources(files: &[(&str, &str)]) -> Sources {
    files
        .iter()
        .map(|(p, t)| ((*p).to_string(), (*t).to_string()))
        .collect()
}

#[test]
fn test_code_neither_raises_nor_lowers_the_number() {
    // Two lines of production code, one of them never run, beside a test module, a test file
    // and a tests folder that all ran (or, in the folder, never did).
    let sources = sources(&[
        (
            "crates/a/src/lib.rs",
            "fn ran() {}\nfn never_ran() {}\n#[cfg(test)]\nmod tests {\n    fn t() {}\n    fn u() {}\n}\n#[cfg(test)]\nmod more_tests;\n",
        ),
        ("crates/a/src/more_tests.rs", "fn t() {}\nfn u() {}\n"),
        ("crates/a/src/tests/kit.rs", "fn k() {}\n"),
    ]);
    let json = report(&[
        traced(
            "crates/a/src/lib.rs",
            &[Some(3), Some(0), None, None, Some(1), Some(1), None],
        ),
        traced("crates/a/src/more_tests.rs", &[Some(1), Some(1)]),
        traced("crates/a/src/tests/kit.rs", &[Some(0)]),
    ]);
    assert_eq!(
        production(&parse(&json).unwrap(), &sources).unwrap(),
        vec![(
            "crates/a/src/lib.rs".to_string(),
            Metric {
                count: 2,
                covered: 1
            }
        )]
    );
}

#[test]
fn a_line_counts_as_llvm_cov_counts_it() {
    let s = |line, count, has_count, entry, gap| Segment {
        line,
        count,
        has_count,
        entry,
        gap,
    };
    // 1: a function starts and runs. 2: goes on. 3: a branch that never ran starts and ends on
    // a line the function reaches. 4: a branch that never ran starts. 5: goes on. 6: back in
    // the function. 7: the function ends. 8: nothing. 9: a function that never ran.
    let file = [
        s(1, 2, true, true, false),
        s(3, 0, true, true, false),
        s(3, 2, true, false, false),
        s(4, 0, true, true, false),
        s(6, 2, true, false, false),
        s(7, 0, false, false, false),
        s(9, 0, true, true, false),
        s(9, 0, false, false, false),
    ];
    // Line 4 is reached by the function too, so only 5 is wholly untouched, and 6 is entered
    // from the branch above it.
    assert_eq!(
        production_file_lines(&file, |_| false),
        Metric {
            count: 8,
            covered: 5
        }
    );
    assert_eq!(
        production_file_lines(&file, |line| line > 4),
        Metric {
            count: 4,
            covered: 4
        }
    );
    assert_eq!(production_file_lines(&[], |_| false), NOTHING);
}

#[test]
fn a_report_that_cannot_tell_test_code_is_refused() {
    let sources = sources(&[("crates/a/src/lib.rs", "fn a() {}\n")]);
    let summary = report(&[file("/w/crates/a/src/lib.rs", (1, 1), (0, 0))]);
    let error = check_against(&summary, &sources).unwrap_err().to_string();
    assert!(error.contains("--skip-functions"), "{error}");
    let stranger = report(&[traced("crates/a/src/gone.rs", &[Some(1)])]);
    let error = check_against(&stranger, &sources).unwrap_err().to_string();
    assert!(error.contains("not in this checkout"), "{error}");
}

#[test]
fn a_report_that_lost_a_crate_is_refused() {
    let sources = sources(&[
        ("crates/a/src/lib.rs", "fn a() {}\n"),
        ("crates/b/src/lib.rs", "fn b() {}\n"),
        ("crates/b/tests/whole.rs", "fn t() {}\n"),
        ("xtask/src/main.rs", "fn main() {}\n"),
    ]);
    // `crates/ab` is another crate, not a part of `a` or `b`.
    let json = report(&[
        file("/w/crates/a/src/lib.rs", (1, 1), (0, 0)),
        file("/w/crates/ab/src/lib.rs", (1, 1), (0, 0)),
    ]);
    let files = parse(&json).unwrap();
    assert_eq!(
        missing_crates(&files, &sources),
        ["incomplete report: nothing of b was measured"]
    );
    // The gate itself says so, beside everything else that is wrong with the report.
    let partial = report(&[format!(
        r#"{{"filename":"/w/crates/a/src/lib.rs","segments":[{}],"summary":{{"lines":{{"count":1,"covered":1}}}}}}"#,
        segments_of(&[Some(1)])
    )]);
    let error = check_against(&partial, &sources).unwrap_err().to_string();
    assert!(error.contains("nothing of b was measured"), "{error}");
    assert!(!error.contains("nothing of a was measured"), "{error}");
}

#[test]
fn a_crate_below_its_floor_is_named_with_what_is_missing_and_how_to_see_it() {
    for &(name, floor) in PRODUCTION_FLOORS {
        let at = |covered| {
            vec![(
                format!("crates/{name}/src/lib.rs"),
                Metric {
                    count: 10_000,
                    covered,
                },
            )]
        };
        assert!(production_problems(&at(floor)).is_empty());
        let problems = production_problems(&at(floor - 3));
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with(name), "{problems:?}");
        assert!(problems[0].contains("3 more to cover"), "{problems:?}");
        assert!(problems[0].contains(&format!("-p {name} ")), "{problems:?}");
    }
    // A report that lost the crate altogether does not pass.
    assert_eq!(production_problems(&[]).len(), PRODUCTION_FLOORS.len());
}

/// The number written for people is the number enforced.
#[test]
fn the_documents_promise_what_the_gate_enforces() {
    let sources_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let words = |name: &str| {
        std::fs::read_to_string(sources_root.join(name))
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let whole = |bps: u64| {
        assert_eq!(bps % 100, 0, "a floor is promised in whole percents");
        bps / 100
    };
    let (_, core) = PRODUCTION_FLOORS
        .iter()
        .find(|(name, _)| *name == "lumap-core")
        .unwrap();
    let core = format!("{} % of `lumap-core`'s production code", whole(*core));
    let workspace = format!(
        "{} % of the workspace's lines, tests included",
        whole(MIN_LINE_BPS)
    );
    for name in ["CLAUDE.md", "CONTRIBUTING.md"] {
        let text = words(name);
        assert!(text.contains(&core), "{name} does not say: {core}");
        assert!(
            text.contains(&workspace),
            "{name} does not say: {workspace}"
        );
    }
}
