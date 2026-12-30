//! Coverage gate: keep the measured baseline while tests expand.
//!
//! The last full report read before these floors were set (CI run 49271264311, 2026-12-14)
//! covered 134,048/155,555 lines (86.17 %) and 230,349/265,054 regions (86.91 %). The
//! workspace floors are what `CLAUDE.md` promises (85 %), below what was measured. The gate
//! prints each crate's own lines so its floor can be raised from a measured number.

use anyhow::Context;
use serde_json::Value;

/// Files that need a real window or GPU surface to run and are therefore exempt. Keep logic out
/// of them: anything testable belongs in a covered module. Paths are workspace-relative with
/// forward slashes.
pub const EXCLUDED: &[&str] = &[];

/// Workspace line coverage floor (85.00 %, as `CLAUDE.md` promises; 86.17 % measured).
pub const MIN_LINE_BPS: u64 = 8_500;
/// Workspace region coverage floor (85.00 %; 86.91 % measured).
pub const MIN_REGION_BPS: u64 = 8_500;
/// Prevent a truncated coverage report from accidentally passing: about 90 % of the 155,555
/// lines measured.
pub const MIN_MEASURED_LINES: u64 = 140_000;
/// Per-crate minimum line coverage floors (basis points). When a report includes files from a
/// crate, that crate's total line coverage must stay at or above its floor.
pub const CRATE_FLOORS: &[(&str, u64)] = &[
    ("lumap-core", 7_500),
    ("lumap-vision", 7_000),
    ("lumap-sources", 6_000),
    ("lumap-control", 7_000),
    ("lumap-render", 7_000),
    ("lumap-session", 6_000),
    ("lumap-app", 6_000),
];

/// One measured metric of one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metric {
    /// Items llvm-cov counted.
    pub count: u64,
    /// Items executed.
    pub covered: u64,
}

/// Coverage of one source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileCoverage {
    /// Workspace-relative path with forward slashes.
    pub path: String,
    /// Lines.
    pub lines: Metric,
    /// Regions.
    pub regions: Metric,
    /// Branches (count 0 when not instrumented).
    pub branches: Metric,
}

/// Normalises an absolute llvm-cov filename to a workspace-relative path starting at the last
/// `crates/` or `xtask/` component.
pub fn relative(filename: &str) -> String {
    let f = filename.replace('\\', "/");
    ["/crates/", "/xtask/"]
        .iter()
        .filter_map(|k| f.rfind(k).map(|i| f[i + 1..].to_string()))
        .min_by_key(String::len)
        .unwrap_or(f)
}

fn metric(summary: &Value, key: &str) -> Metric {
    let m = &summary[key];
    Metric {
        count: m["count"].as_u64().unwrap_or(0),
        covered: m["covered"].as_u64().unwrap_or(0),
    }
}

/// Parses the per-file summaries of a llvm-cov JSON export.
pub fn parse(json: &str) -> anyhow::Result<Vec<FileCoverage>> {
    let v: Value = serde_json::from_str(json).context("coverage json is not valid json")?;
    let files = v["data"][0]["files"]
        .as_array()
        .context("no files in coverage json")?;
    Ok(files
        .iter()
        .map(|f| {
            let s = &f["summary"];
            FileCoverage {
                path: relative(f["filename"].as_str().unwrap_or_default()),
                lines: metric(s, "lines"),
                regions: metric(s, "regions"),
                branches: metric(s, "branches"),
            }
        })
        .collect())
}

/// Sum coverage across all non-excluded workspace files.
pub fn totals(files: &[FileCoverage]) -> (Metric, Metric, Metric) {
    let mut lines = Metric {
        count: 0,
        covered: 0,
    };
    let mut regions = lines;
    let mut branches = lines;
    for f in files
        .iter()
        .filter(|f| !EXCLUDED.contains(&f.path.as_str()))
    {
        lines.count += f.lines.count;
        lines.covered += f.lines.covered;
        regions.count += f.regions.count;
        regions.covered += f.regions.covered;
        branches.count += f.branches.count;
        branches.covered += f.branches.covered;
    }
    (lines, regions, branches)
}

fn below(metric: Metric, minimum_bps: u64) -> bool {
    metric.count == 0
        || u128::from(metric.covered) * 10_000 < u128::from(minimum_bps) * u128::from(metric.count)
}

/// The lines of one crate's non-excluded files, summed.
pub fn crate_lines(files: &[FileCoverage], crate_name: &str) -> Metric {
    let prefix = format!("crates/{crate_name}/");
    files
        .iter()
        .filter(|f| f.path.starts_with(&prefix) && !EXCLUDED.contains(&f.path.as_str()))
        .fold(
            Metric {
                count: 0,
                covered: 0,
            },
            |mut acc, f| {
                acc.count += f.lines.count;
                acc.covered += f.lines.covered;
                acc
            },
        )
}

/// Basis points of `metric` covered (0 when nothing was counted).
fn bps(metric: Metric) -> u64 {
    if metric.count == 0 {
        0
    } else {
        u64::try_from(u128::from(metric.covered) * 10_000 / u128::from(metric.count))
            .unwrap_or(u64::MAX)
    }
}

/// Problems with the report: regression below baseline, insufficient instrumentation, or
/// stale exclusions. Branches are gated when the llvm-cov target instruments them.
pub fn problems(files: &[FileCoverage]) -> Vec<String> {
    let mut out = Vec::new();
    let (lines, regions, branches) = totals(files);
    if lines.count < MIN_MEASURED_LINES {
        out.push(format!(
            "incomplete report: {} measured lines, expected at least {MIN_MEASURED_LINES}",
            lines.count
        ));
    }
    for (name, metric, minimum) in [
        ("lines", lines, MIN_LINE_BPS),
        ("regions", regions, MIN_REGION_BPS),
    ] {
        if below(metric, minimum) {
            out.push(format!(
                "{name}: {}/{} covered, below {}.{:02}% baseline",
                metric.covered,
                metric.count,
                minimum / 100,
                minimum % 100
            ));
        }
    }
    if branches.count > 0 && below(branches, MIN_REGION_BPS) {
        out.push(format!(
            "branches: {}/{} covered, below region baseline",
            branches.covered, branches.count
        ));
    }
    for &(crate_name, min_bps) in CRATE_FLOORS {
        let crate_lines = crate_lines(files, crate_name);
        if crate_lines.count == 0 {
            if !files.is_empty() {
                out.push(format!(
                    "{crate_name}: missing from coverage report (0 measured lines)"
                ));
            }
        } else if below(crate_lines, min_bps) {
            out.push(format!(
                "{crate_name}: {}/{} lines covered, below {}.{:02}% crate floor",
                crate_lines.covered,
                crate_lines.count,
                min_bps / 100,
                min_bps % 100
            ));
        }
    }
    for excluded in EXCLUDED {
        if !files.iter().any(|f| f.path == *excluded) {
            out.push(format!("{excluded}: excluded but not in the report"));
        }
    }
    out
}

/// Parses `json`, prints a summary and fails if the measured baseline is not met.
pub fn check(json: &str) -> anyhow::Result<()> {
    let files = parse(json)?;
    let (lines, regions, branches) = totals(&files);
    println!(
        "coverage: {} files, {}/{} lines, {}/{} regions, {}/{} branches, {} excluded",
        files.len(),
        lines.covered,
        lines.count,
        regions.covered,
        regions.count,
        branches.covered,
        branches.count,
        EXCLUDED.len()
    );
    for &(crate_name, min_bps) in CRATE_FLOORS {
        let m = crate_lines(&files, crate_name);
        let got = bps(m);
        println!(
            "  {crate_name}: {}/{} lines, {}.{:02}% (floor {}.{:02}%)",
            m.covered,
            m.count,
            got / 100,
            got % 100,
            min_bps / 100,
            min_bps % 100
        );
    }
    let p = problems(&files);
    anyhow::ensure!(p.is_empty(), "coverage baseline not met:\n{}", p.join("\n"));
    println!("coverage baseline satisfied; increase thresholds as tests expand");
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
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
        assert!(check(&json).is_err());
    }

    #[test]
    fn gate_preserves_measured_main_baseline_and_rejects_regressions() {
        fn measured(lines: (u64, u64), regions: (u64, u64)) -> Vec<FileCoverage> {
            let crates = CRATE_FLOORS.len() as u64;
            let (mut rem_lc, mut rem_ln) = lines;
            let (mut rem_rc, mut rem_rn) = regions;
            CRATE_FLOORS
                .iter()
                .enumerate()
                .map(|(i, &(name, _))| {
                    let left = crates - i as u64;
                    let lc = rem_lc / left;
                    let ln = rem_ln / left;
                    let rc = rem_rc / left;
                    let rn = rem_rn / left;
                    rem_lc -= lc;
                    rem_ln -= ln;
                    rem_rc -= rc;
                    rem_rn -= rn;
                    FileCoverage {
                        path: format!("crates/{name}/src/code.rs"),
                        lines: Metric {
                            covered: lc,
                            count: ln,
                        },
                        regions: Metric {
                            covered: rc,
                            count: rn,
                        },
                        branches: Metric {
                            covered: 0,
                            count: 0,
                        },
                    }
                })
                .collect()
        }
        // The report the floors were read from passes.
        let baseline = measured((134_048, 155_555), (230_349, 265_054));
        assert!(problems(&baseline).is_empty(), "{:?}", problems(&baseline));
        // 83.6 % of lines.
        assert!(problems(&measured((130_000, 155_555), (230_349, 265_054)))
            .iter()
            .any(|p| p.starts_with("lines:")));
        // 83.0 % of regions.
        assert!(problems(&measured((134_048, 155_555), (220_000, 265_054)))
            .iter()
            .any(|p| p.starts_with("regions:")));
        // 86.3 % of too few lines.
        assert!(problems(&measured((120_000, 139_000), (230_349, 265_054)))
            .iter()
            .any(|p| p.starts_with("incomplete")));
    }

    #[test]
    fn non_empty_report_missing_a_crate_in_floors_fails() {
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
        };
        // All crates except lumap-vision; workspace totals stay well above 85% and 140k lines.
        let missing_one = vec![
            mk("crates/lumap-core/src/lib.rs", 26_000, 28_000),
            mk("crates/lumap-sources/src/lib.rs", 26_000, 28_000),
            mk("crates/lumap-control/src/lib.rs", 26_000, 28_000),
            mk("crates/lumap-render/src/lib.rs", 26_000, 28_000),
            mk("crates/lumap-session/src/lib.rs", 26_000, 28_000),
            mk("crates/lumap-app/src/lib.rs", 26_000, 28_000),
        ];
        let errs = problems(&missing_one);
        assert!(
            errs.iter()
                .any(|e| e == "lumap-vision: missing from coverage report (0 measured lines)"),
            "expected missing lumap-vision error, got {errs:?}"
        );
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
        };
        // 175,000 lines in all; 157,000 covered (89.7 %).
        let passing = vec![
            mk("crates/lumap-core/src/lib.rs", 24_500, 25_000),
            mk("crates/lumap-vision/src/lib.rs", 20_000, 25_000),
            mk("crates/lumap-sources/src/lib.rs", 22_500, 25_000),
            mk("crates/lumap-control/src/lib.rs", 22_500, 25_000),
            mk("crates/lumap-render/src/lib.rs", 22_500, 25_000),
            mk("crates/lumap-session/src/lib.rs", 22_500, 25_000),
            mk("crates/lumap-app/src/lib.rs", 22_500, 25_000),
        ];
        assert!(problems(&passing).is_empty(), "{:?}", problems(&passing));
        assert_eq!(bps(crate_lines(&passing, "lumap-core")), 9_800);
        assert_eq!(bps(crate_lines(&passing, "lumap-nobody")), 0);

        let mut regressed = passing;
        regressed[1].lines.covered = 16_250; // 65% < 70% lumap-vision floor, while workspace stays 153,250/175,000 = 87.6% >= 85%
        let errs = problems(&regressed);
        assert!(
            errs.iter().any(|e| e.starts_with("lumap-vision:")),
            "expected lumap-vision floor error, got {errs:?}"
        );
    }
}
