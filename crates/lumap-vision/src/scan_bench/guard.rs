//! Saved scan-bench baseline format and regression guard.
//!
//! Compares two runs over the same room seeds and fails when any tracked metric drops beyond its
//! [`Allowance`]. Uses plain hand-written TOML so `lumap-vision` adds no extra dependencies.

use super::real::Preset;
use super::report::Report;
use super::score::{share, through, Table};
use std::fmt::{self, Write as _};

/// Tracked metrics for one camera preset or an overall table.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Camera preset name, or `"all"` / `"simple"`.
    pub name: String,
    /// Lit places read by the map, in per cent.
    pub read_pct: f64,
    /// Read places whose band is fine and right, in per cent.
    pub fine_pct: f64,
    /// Readings that are wrong beyond tolerance, in per cent.
    pub wrong_pct: f64,
    /// Faces matched by an outline.
    pub faces_found: usize,
    /// Total faces asked for.
    pub faces_total: usize,
    /// Outlines that matched no wanted face.
    pub spare: usize,
    /// Median corner error of matched faces, in camera pixels.
    pub corner_mid_px: f64,
    /// 90th-percentile corner error of matched faces, in camera pixels.
    pub corner_p90_px: f64,
    /// Sides found within 1 camera pixel, in per cent.
    pub within_1px: f64,
    /// Sides found within 2 camera pixels, in per cent.
    pub within_2px: f64,
    /// Sides found within 5 camera pixels, in per cent.
    pub within_5px: f64,
    /// Median absolute area error of matched faces, in per cent.
    pub size_err_mid_pct: f64,
    /// 90th-percentile outward spill width of matched faces, in millimetres.
    pub spill_p90_mm: f64,
}

impl Row {
    /// Builds a row from a [`Table`] and optional [`Report`] reading stats.
    fn from_table(name: impl Into<String>, table: &Table, shares: [f64; 3]) -> Self {
        let mid = |vals: &[f64]| through(vals.iter().copied(), 0.5).unwrap_or(0.0);
        let p90 = |vals: &[f64]| through(vals.iter().copied(), 0.9).unwrap_or(0.0);
        Self {
            name: name.into(),
            read_pct: shares[0],
            fine_pct: shares[1],
            wrong_pct: shares[2],
            faces_found: table.faces_found,
            faces_total: table.faces,
            spare: table.spare,
            corner_mid_px: mid(&table.corners),
            corner_p90_px: p90(&table.corners),
            within_1px: table.within(1.0, None),
            within_2px: table.within(2.0, None),
            within_5px: table.within(5.0, None),
            size_err_mid_pct: mid(&table.size_errors_pct),
            spill_p90_mm: p90(&table.spill_mm),
        }
    }
}

/// A saved scan-bench baseline covering one set of room seeds.
#[derive(Debug, Clone, PartialEq)]
pub struct Baseline {
    /// Which rooms were scanned (for example `"1 to 12"`).
    pub rooms: String,
    /// One row per camera preset plus `"all"`, or one `"simple"` row.
    pub rows: Vec<Row>,
}

impl Baseline {
    /// Captures a baseline from `--cameras` reports.
    #[must_use]
    pub fn from_reports(rooms: impl Into<String>, reports: &[(Preset, Report)]) -> Self {
        let mut all = Report::default();
        let mut rows = Vec::with_capacity(reports.len() + 1);
        for (preset, report) in reports {
            rows.push(Row::from_table(
                preset.name(),
                &report.table,
                report.shares(),
            ));
            all.join(report.clone());
        }
        rows.push(Row::from_table("all", &all.table, all.shares()));
        Self {
            rooms: rooms.into(),
            rows,
        }
    }

    /// Captures a baseline from a simple-camera [`Table`].
    #[must_use]
    pub fn from_table(rooms: impl Into<String>, table: &Table) -> Self {
        let shares = [
            share(table.read, table.lit),
            0.0,
            share(table.misread, table.read),
        ];
        Self {
            rooms: rooms.into(),
            rows: vec![Row::from_table("simple", table, shares)],
        }
    }

    /// Encodes the baseline as plain TOML.
    #[must_use]
    pub fn to_toml(&self) -> String {
        let mut out = format!("rooms = \"{}\"\n", escape(&self.rooms));
        for row in &self.rows {
            let _ = write!(
                out,
                "\n[[rows]]\n\
                 name = \"{}\"\n\
                 read_pct = {:.3}\n\
                 fine_pct = {:.3}\n\
                 wrong_pct = {:.3}\n\
                 faces_found = {}\n\
                 faces_total = {}\n\
                 spare = {}\n\
                 corner_mid_px = {:.3}\n\
                 corner_p90_px = {:.3}\n\
                 within_1px = {:.3}\n\
                 within_2px = {:.3}\n\
                 within_5px = {:.3}\n\
                 size_err_mid_pct = {:.3}\n\
                 spill_p90_mm = {:.3}\n",
                escape(&row.name),
                row.read_pct,
                row.fine_pct,
                row.wrong_pct,
                row.faces_found,
                row.faces_total,
                row.spare,
                row.corner_mid_px,
                row.corner_p90_px,
                row.within_1px,
                row.within_2px,
                row.within_5px,
                row.size_err_mid_pct,
                row.spill_p90_mm,
            );
        }
        out
    }

    /// Parses a baseline written by [`Baseline::to_toml`].
    ///
    /// # Errors
    /// Returns a human-readable error if the text is malformed or missing required fields.
    pub fn parse_toml(text: &str) -> Result<Self, String> {
        let mut rooms: Option<String> = None;
        let mut rows: Vec<Row> = Vec::new();
        let mut current: Option<RowBuilder> = None;
        for (line_no, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line == "[[rows]]" {
                if let Some(b) = current.take() {
                    rows.push(b.finish(line_no + 1)?);
                }
                current = Some(RowBuilder::default());
                continue;
            }
            let (key, val) = line
                .split_once('=')
                .ok_or_else(|| format!("line {}: expected key = value", line_no + 1))?;
            let (key, val) = (key.trim(), val.trim());
            if let Some(b) = current.as_mut() {
                b.set(key, val, line_no + 1)?;
            } else if key == "rooms" {
                rooms = Some(unquote(val, line_no + 1)?);
            } else {
                return Err(format!(
                    "line {}: unknown top-level key `{key}`",
                    line_no + 1
                ));
            }
        }
        if let Some(b) = current.take() {
            rows.push(b.finish(text.lines().count())?);
        }
        let rooms = rooms.ok_or_else(|| "missing `rooms` header".to_owned())?;
        Ok(Self { rooms, rows })
    }
}

/// How far each metric may slip before the guard fails.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Allowance {
    /// Allowed drop in `read_pct` (percentage points).
    pub read_pct: f64,
    /// Allowed drop in `fine_pct` (percentage points).
    pub fine_pct: f64,
    /// Allowed rise in `wrong_pct` (percentage points).
    pub wrong_pct: f64,
    /// Allowed drop in matched face count per row.
    pub faces_lost: usize,
    /// Allowed drop in `within_1px`, `within_2px`, and `within_5px` (percentage points).
    pub within_px: f64,
    /// Allowed rise in `corner_mid_px` and `corner_p90_px` (camera pixels).
    pub corner_px: f64,
    /// Allowed rise in `size_err_mid_pct` (percentage points).
    pub size_err_pct: f64,
    /// Allowed rise in `spill_p90_mm` (millimetres).
    pub spill_mm: f64,
}

impl Default for Allowance {
    fn default() -> Self {
        Self {
            read_pct: 2.0,
            fine_pct: 2.0,
            wrong_pct: 1.0,
            faces_lost: 1,
            within_px: 3.0,
            corner_px: 0.5,
            size_err_pct: 2.0,
            spill_mm: 5.0,
        }
    }
}

/// One metric that slipped beyond its allowance.
#[derive(Debug, Clone, PartialEq)]
pub struct Violation {
    /// Row name where the regression happened.
    pub row: String,
    /// Metric name.
    pub metric: &'static str,
    /// Saved baseline value.
    pub base: f64,
    /// Current measured value.
    pub now: f64,
    /// Maximum allowed slip.
    pub limit: f64,
}

/// Result of comparing a current run against a saved [`Baseline`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comparison {
    /// All regressions beyond the allowance (empty when passing).
    pub violations: Vec<Violation>,
}

impl Comparison {
    /// True when no metric regressed beyond its allowance.
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.violations.is_empty()
    }
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.violations.is_empty() {
            return write!(f, "scan-bench guard: ok (no regressions past allowance)");
        }
        writeln!(
            f,
            "scan-bench guard: FAILED ({})",
            lumap_core::words::count(self.violations.len(), "regression")
        )?;
        for v in &self.violations {
            writeln!(
                f,
                "  - {} {}: base {:.3} -> now {:.3} (allowance {:.3})",
                v.row, v.metric, v.base, v.now, v.limit
            )?;
        }
        Ok(())
    }
}

fn push_drop(
    out: &mut Vec<Violation>,
    row: &str,
    metric: &'static str,
    base: f64,
    now: f64,
    limit: f64,
) {
    if base - now > limit {
        out.push(Violation {
            row: row.to_owned(),
            metric,
            base,
            now,
            limit,
        });
    }
}

fn push_rise(
    out: &mut Vec<Violation>,
    row: &str,
    metric: &'static str,
    base: f64,
    now: f64,
    limit: f64,
) {
    if now - base > limit {
        out.push(Violation {
            row: row.to_owned(),
            metric,
            base,
            now,
            limit,
        });
    }
}

fn check_row(out: &mut Vec<Violation>, b: &Row, n: &Row, a: &Allowance) {
    let r = b.name.as_str();
    push_drop(out, r, "read_pct", b.read_pct, n.read_pct, a.read_pct);
    push_drop(out, r, "fine_pct", b.fine_pct, n.fine_pct, a.fine_pct);
    push_rise(out, r, "wrong_pct", b.wrong_pct, n.wrong_pct, a.wrong_pct);
    push_drop(
        out,
        r,
        "faces_found",
        b.faces_found as f64,
        n.faces_found as f64,
        a.faces_lost as f64,
    );
    push_drop(
        out,
        r,
        "within_1px",
        b.within_1px,
        n.within_1px,
        a.within_px,
    );
    push_drop(
        out,
        r,
        "within_2px",
        b.within_2px,
        n.within_2px,
        a.within_px,
    );
    push_drop(
        out,
        r,
        "within_5px",
        b.within_5px,
        n.within_5px,
        a.within_px,
    );
    push_rise(
        out,
        r,
        "corner_mid_px",
        b.corner_mid_px,
        n.corner_mid_px,
        a.corner_px,
    );
    push_rise(
        out,
        r,
        "corner_p90_px",
        b.corner_p90_px,
        n.corner_p90_px,
        a.corner_px,
    );
    push_rise(
        out,
        r,
        "size_err_mid_pct",
        b.size_err_mid_pct,
        n.size_err_mid_pct,
        a.size_err_pct,
    );
    push_rise(
        out,
        r,
        "spill_p90_mm",
        b.spill_p90_mm,
        n.spill_p90_mm,
        a.spill_mm,
    );
}

/// Compares `now` against `base` using `allowance`.
#[must_use]
pub fn compare(base: &Baseline, now: &Baseline, allowance: &Allowance) -> Comparison {
    let mut violations = Vec::new();
    for b in &base.rows {
        let Some(n) = now.rows.iter().find(|r| r.name == b.name) else {
            violations.push(Violation {
                row: b.name.clone(),
                metric: "missing_row",
                base: 1.0,
                now: 0.0,
                limit: 0.0,
            });
            continue;
        };
        check_row(&mut violations, b, n, allowance);
    }
    Comparison { violations }
}

#[derive(Default)]
struct RowBuilder {
    name: Option<String>,
    read_pct: f64,
    fine_pct: f64,
    wrong_pct: f64,
    faces_found: usize,
    faces_total: usize,
    spare: usize,
    corner_mid_px: f64,
    corner_p90_px: f64,
    within_1px: f64,
    within_2px: f64,
    within_5px: f64,
    size_err_mid_pct: f64,
    spill_p90_mm: f64,
}

impl RowBuilder {
    fn set(&mut self, key: &str, val: &str, line: usize) -> Result<(), String> {
        let num = |s: &str| {
            s.parse::<f64>()
                .map_err(|_| format!("line {line}: invalid float `{s}` for `{key}`"))
        };
        let int = |s: &str| {
            s.parse::<usize>()
                .map_err(|_| format!("line {line}: invalid integer `{s}` for `{key}`"))
        };
        match key {
            "name" => self.name = Some(unquote(val, line)?),
            "read_pct" => self.read_pct = num(val)?,
            "fine_pct" => self.fine_pct = num(val)?,
            "wrong_pct" => self.wrong_pct = num(val)?,
            "faces_found" => self.faces_found = int(val)?,
            "faces_total" => self.faces_total = int(val)?,
            "spare" => self.spare = int(val)?,
            "corner_mid_px" => self.corner_mid_px = num(val)?,
            "corner_p90_px" => self.corner_p90_px = num(val)?,
            "within_1px" => self.within_1px = num(val)?,
            "within_2px" => self.within_2px = num(val)?,
            "within_5px" => self.within_5px = num(val)?,
            "size_err_mid_pct" => self.size_err_mid_pct = num(val)?,
            "spill_p90_mm" => self.spill_p90_mm = num(val)?,
            _ => return Err(format!("line {line}: unknown row key `{key}`")),
        }
        Ok(())
    }

    fn finish(self, line: usize) -> Result<Row, String> {
        let name = self
            .name
            .ok_or_else(|| format!("line {line}: row missing `name`"))?;
        Ok(Row {
            name,
            read_pct: self.read_pct,
            fine_pct: self.fine_pct,
            wrong_pct: self.wrong_pct,
            faces_found: self.faces_found,
            faces_total: self.faces_total,
            spare: self.spare,
            corner_mid_px: self.corner_mid_px,
            corner_p90_px: self.corner_p90_px,
            within_1px: self.within_1px,
            within_2px: self.within_2px,
            within_5px: self.within_5px,
            size_err_mid_pct: self.size_err_mid_pct,
            spill_p90_mm: self.spill_p90_mm,
        })
    }
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn unquote(val: &str, line: usize) -> Result<String, String> {
    let inner = val
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| format!("line {line}: expected quoted string"))?;
    Ok(inner.replace("\\\"", "\"").replace("\\\\", "\\"))
}
