//! Coverage gate: the floors `CLAUDE.md` and `CONTRIBUTING.md` promise.
//!
//! Two numbers are read from one report. *Production code* leaves out every test module and
//! test file (`coverage/test_code.rs`): tests run themselves, so counting them flatters the
//! number. *Tests included* is llvm-cov's own summary: test modules inside a file count, while
//! cargo-llvm-cov itself leaves out `tests.rs`, `*_tests.rs` and `tests/`. [`PRODUCTION_FLOORS`] holds the crates
//! whose production code has been measured; the others, and the workspace as a whole, are held
//! to their number with tests included until a full run has printed their production number.
//!
//! The last full report read before the floors with tests were checked (CI run 50929864739,
//! 2026-12-21) covered 301,399/346,804 lines (86.91 %) and 512,043/586,073 regions (87.37 %).

mod test_code;

use anyhow::{ensure, Context};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use test_code::{Sources, TestCode};

/// Files that need a real window or GPU surface to run and are therefore exempt. Keep logic out
/// of them: anything testable belongs in a covered module. Paths are workspace-relative with
/// forward slashes.
pub const EXCLUDED: &[&str] = &[];

/// Workspace line coverage floor with tests included (85.00 %; 86.91 % measured).
pub const MIN_LINE_BPS: u64 = 8_500;
/// Workspace region coverage floor with tests included (85.00 %; 87.37 % measured).
pub const MIN_REGION_BPS: u64 = 8_500;
/// Prevent a truncated coverage report from accidentally passing: about 90 % of the 346,804
/// lines measured.
pub const MIN_MEASURED_LINES: u64 = 310_000;
/// Floors for the lines of a crate's production code (basis points), each below what was
/// measured. Core: 34,323/39,451 lines (87.00 %) on 2026-12-22, by core's own tests alone; CI
/// runs those and every other crate's. One point is left for property tests, which take other
/// paths from run to run.
pub const PRODUCTION_FLOORS: &[(&str, u64)] = &[("lumap-core", 8_600)];
/// Per-crate minimum line coverage floors with tests included (basis points). When a report
/// includes files from a crate, that crate's total line coverage must stay at or above its floor;
/// a crate the report leaves out is refused by [`missing_crates`].
pub const CRATE_FLOORS: &[(&str, u64)] = &[
    ("lumap-core", 7_500),
    ("lumap-vision", 7_000),
    ("lumap-sources", 6_000),
    ("lumap-control", 7_000),
    ("lumap-render", 7_000),
    ("lumap-session", 6_000),
    ("lumap-app", 6_000),
];

/// One stretch boundary of a file as llvm-cov exports it: from here to the next one, the code
/// ran `count` times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    /// Line, from 1.
    line: u64,
    /// Times executed.
    count: u64,
    /// False where nothing was counted (a comment, the space between two functions).
    has_count: bool,
    /// A region starts here (rather than an outer one going on).
    entry: bool,
    /// The space between two regions.
    gap: bool,
}

/// One measured metric of one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metric {
    /// Items llvm-cov counted.
    pub count: u64,
    /// Items executed.
    pub covered: u64,
}

const NOTHING: Metric = Metric {
    count: 0,
    covered: 0,
};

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
    /// What ran where; `None` when the report was made with `--summary-only`.
    pub segments: Option<Vec<Segment>>,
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

/// Reads `[line, column, count, has count, region entry, gap region]` rows.
fn segments(rows: &[Value]) -> Vec<Segment> {
    rows.iter()
        .map(|r| Segment {
            line: r[0].as_u64().unwrap_or(0),
            count: r[2].as_u64().unwrap_or(0),
            has_count: r[3].as_bool().unwrap_or(false),
            entry: r[4].as_bool().unwrap_or(false),
            gap: r[5].as_bool().unwrap_or(false),
        })
        .collect()
}

/// The lines of one file that hold code and are not test code, by llvm-cov's own rule for a
/// line (`LineCoverageStats`): a line counts as often as the busiest region that starts on it,
/// or as the region that reaches it from above when none does.
fn production_file_lines(segments: &[Segment], is_test: impl Fn(u64) -> bool) -> Metric {
    let mut out = NOTHING;
    let mut above: Option<Segment> = None;
    let mut rest = segments;
    let last = segments.last().map_or(0, |s| s.line);
    for line in segments.first().map_or(1, |s| s.line)..=last {
        let here;
        (here, rest) = rest.split_at(rest.iter().take_while(|s| s.line == line).count());
        let starts = || here.iter().filter(|s| s.has_count && s.entry && !s.gap);
        let reached = above.filter(|s| s.has_count);
        let skipped = here.first().is_some_and(|s| !s.has_count && s.entry);
        let holds_code =
            here.iter().any(|s| s.has_count && s.entry) || (!skipped && reached.is_some());
        if holds_code && !is_test(line) {
            let count = starts()
                .map(|s| s.count)
                .chain(reached.map(|s| s.count))
                .max()
                .unwrap_or(0);
            out.count += 1;
            out.covered += u64::from(count > 0);
        }
        above = here.last().copied().or(above);
    }
    out
}

/// The lines of production code of each file that has any, with every test module and test
/// file left out.
pub fn production(
    files: &[FileCoverage],
    sources: &Sources,
) -> anyhow::Result<Vec<(String, Metric)>> {
    let tests = TestCode::find(sources)?;
    let mut out = Vec::new();
    for f in files {
        let ours = f.path.starts_with("crates/") || f.path.starts_with("xtask/");
        if !ours || EXCLUDED.contains(&f.path.as_str()) || tests.is_test_file(&f.path) {
            continue;
        }
        ensure!(
            sources.contains_key(&f.path),
            "{} is in the coverage report but not in this checkout: measure this checkout",
            f.path
        );
        let segments = f.segments.as_deref().with_context(|| {
            format!(
                "the coverage report does not say which lines of {} ran, so test code cannot be \
                 told from production code: make it with --skip-functions, not --summary-only",
                f.path
            )
        })?;
        let lines = production_file_lines(segments, |line| tests.is_test_line(&f.path, line));
        if lines.count > 0 {
            out.push((f.path.clone(), lines));
        }
    }
    Ok(out)
}

/// The production lines of the files under `prefix`, summed.
fn production_under(production: &[(String, Metric)], prefix: &str) -> Metric {
    production
        .iter()
        .filter(|(path, _)| path.starts_with(prefix))
        .fold(NOTHING, |acc, (_, m)| Metric {
            count: acc.count + m.count,
            covered: acc.covered + m.covered,
        })
}

/// Crates whose production code is covered less than promised, each with how many lines are
/// missing and the command that shows them.
pub fn production_problems(production: &[(String, Metric)]) -> Vec<String> {
    let mut out = Vec::new();
    for &(crate_name, min_bps) in PRODUCTION_FLOORS {
        let m = production_under(production, &format!("crates/{crate_name}/"));
        if below(m, min_bps) {
            let needed = (m.count * min_bps).div_ceil(10_000);
            out.push(format!(
                "{crate_name}: {}/{} lines of production code covered ({}), below the {} floor: \
                 {} more to cover. `cargo llvm-cov nextest -p {crate_name} --all-features \
                 --show-missing-lines` lists them",
                m.covered,
                m.count,
                percent(bps(m)),
                percent(min_bps),
                needed.saturating_sub(m.covered)
            ));
        }
    }
    out
}

/// Crates of the checkout that the report says nothing about. The workspace's line count alone
/// would not notice that a small crate is gone.
pub fn missing_crates(files: &[FileCoverage], sources: &Sources) -> Vec<String> {
    let crates: BTreeSet<&str> = sources
        .keys()
        .filter_map(|path| path.strip_prefix("crates/")?.split_once("/src/"))
        .map(|(name, _)| name)
        .collect();
    crates
        .into_iter()
        .filter(|name| crate_lines(files, name).count == 0)
        .map(|name| format!("incomplete report: nothing of {name} was measured"))
        .collect()
}

fn percent(bps: u64) -> String {
    format!("{}.{:02}%", bps / 100, bps % 100)
}

/// Parses the per-file summaries (and segments, when it has them) of a llvm-cov JSON export.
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
                segments: f["segments"].as_array().map(|s| segments(s)),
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
        if crate_lines.count > 0 && below(crate_lines, min_bps) {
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

/// Parses `json`, a report on the checkout at `root`, prints a summary and fails if a floor is
/// not met.
pub fn check(json: &str, root: &Path) -> anyhow::Result<()> {
    check_against(json, &test_code::read_sources(root)?)
}

fn check_against(json: &str, sources: &Sources) -> anyhow::Result<()> {
    let files = parse(json)?;
    let production = production(&files, sources)?;
    let (lines, regions, branches) = totals(&files);
    println!(
        "coverage, tests included: {} files, {}/{} lines, {}/{} regions, {}/{} branches, {} excluded",
        files.len(),
        lines.covered,
        lines.count,
        regions.covered,
        regions.count,
        branches.covered,
        branches.count,
        EXCLUDED.len()
    );
    let all = production_under(&production, "");
    println!(
        "coverage of production code: {} files, {}/{} lines, {}",
        production.len(),
        all.covered,
        all.count,
        percent(bps(all))
    );
    for &(crate_name, min_bps) in CRATE_FLOORS {
        let with_tests = crate_lines(&files, crate_name);
        let m = production_under(&production, &format!("crates/{crate_name}/"));
        let promised = PRODUCTION_FLOORS
            .iter()
            .find(|(name, _)| *name == crate_name)
            .map_or_else(
                || "no floor yet".to_string(),
                |&(_, f)| format!("floor {}", percent(f)),
            );
        println!(
            "  {crate_name}: production {}/{} lines, {} ({promised}); tests included {}/{} lines, {} (floor {})",
            m.covered,
            m.count,
            percent(bps(m)),
            with_tests.covered,
            with_tests.count,
            percent(bps(with_tests)),
            percent(min_bps)
        );
    }
    let mut p = problems(&files);
    p.extend(missing_crates(&files, sources));
    p.extend(production_problems(&production));
    anyhow::ensure!(p.is_empty(), "coverage baseline not met:\n{}", p.join("\n"));
    println!("coverage baseline satisfied; increase thresholds as tests expand");
    Ok(())
}

#[cfg(test)]
mod tests;
