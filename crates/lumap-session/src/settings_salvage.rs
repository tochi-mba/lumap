//! A settings file with a value lumap cannot read loses that value only.
//!
//! The file is read as plain TOML first. When the whole of it does not make [`Settings`], the
//! keys are tried one at a time, in a growing table, and each key that breaks it is left out;
//! a table that breaks it is opened and its own keys are tried the same way, down to
//! [`DEEPEST`] tables. A list that breaks it keeps the entries that read, and each entry left
//! out is named by its place (`recent[2]`). Nothing here names a setting, so a new one is
//! covered without code.
//!
//! The original file is kept, before anything is written over it, as `settings.bad.toml`,
//! then `settings.bad.2.toml` and so on: a later failure never replaces an earlier copy, and
//! only the newest [`KEEP_BAD`] copies are kept.

use super::Settings;
use std::path::{Path, PathBuf};
use toml::{Table, Value};

/// How many tables deep the search for the unreadable keys goes. Below that, the table that
/// cannot be read is dropped whole.
pub const DEEPEST: usize = 4;

/// How many set-aside copies of a settings file are kept; the oldest go first.
pub const KEEP_BAD: usize = 5;

/// Whether `value` makes [`Settings`].
fn reads(value: Value) -> bool {
    value.try_into::<Settings>().is_ok()
}

/// The settings `table` makes, with the dotted names of the keys that had to be left out
/// (empty when the whole table reads).
pub fn keep_readable(table: Table) -> (Settings, Vec<String>) {
    let mut dropped = Vec::new();
    let kept = keep_in(&|v| v, table, "", 0, &mut dropped);
    let settings = Value::Table(kept).try_into().unwrap_or_default();
    (settings, dropped)
}

/// The keys of `table` that may stay. `wrap` puts a table where `table` sits in the whole
/// settings file, so each try reads the whole file as it would be.
fn keep_in(
    wrap: &dyn Fn(Value) -> Value,
    table: Table,
    path: &str,
    depth: usize,
    dropped: &mut Vec<String>,
) -> Table {
    let mut kept = Table::new();
    for (key, value) in table {
        let mut with = kept.clone();
        with.insert(key.clone(), value.clone());
        if reads(wrap(Value::Table(with))) {
            kept.insert(key, value);
            continue;
        }
        let name = format!("{path}{key}");
        if let Value::Array(items) = &value {
            if let Some((good, left_out)) = keep_entries(wrap, &kept, &key, items) {
                kept.insert(key, Value::Array(good));
                dropped.extend(left_out.into_iter().map(|i| format!("{name}[{i}]")));
                continue;
            }
        }
        if let Value::Table(inner) = value {
            if depth + 1 < DEEPEST {
                let base = kept.clone();
                let inner_wrap = |v: Value| {
                    let mut with = base.clone();
                    with.insert(key.clone(), v);
                    wrap(Value::Table(with))
                };
                // A table that cannot be empty (its fields have no defaults) is not opened.
                if reads(inner_wrap(Value::Table(Table::new()))) {
                    let inner_path = format!("{name}.");
                    let inner = keep_in(&inner_wrap, inner, &inner_path, depth + 1, dropped);
                    kept.insert(key, Value::Table(inner));
                    continue;
                }
            }
        }
        dropped.push(name);
    }
    kept
}

/// The entries of the list `items` at `key` that read, one at a time in a growing list, with the
/// places of those left out; `None` when no entry reads, and the list goes whole.
fn keep_entries(
    wrap: &dyn Fn(Value) -> Value,
    kept: &Table,
    key: &str,
    items: &[Value],
) -> Option<(Vec<Value>, Vec<usize>)> {
    let mut good: Vec<Value> = Vec::new();
    let mut left_out = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let mut longer = good.clone();
        longer.push(item.clone());
        let mut with = kept.clone();
        with.insert(key.to_string(), Value::Array(longer.clone()));
        if reads(wrap(Value::Table(with))) {
            good = longer;
        } else {
            left_out.push(i);
        }
    }
    (!good.is_empty()).then_some((good, left_out))
}

/// Paths of settings files that could not be set aside: this run never writes over them.
static HELD: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Keeps `path` as it is for the rest of this run: [`Settings::save_to`] refuses it.
pub fn hold(path: &Path) {
    if let Ok(mut held) = HELD.lock() {
        if !held.iter().any(|p| p == path) {
            held.push(path.to_path_buf());
        }
    }
}

/// Whether `path` is kept as it is (see [`hold`]).
pub fn held(path: &Path) -> bool {
    HELD.lock().is_ok_and(|held| held.iter().any(|p| p == path))
}

/// The name of the `n`th set-aside copy of `path` (`settings.bad.toml`, `settings.bad.2.toml`).
fn bad_name(path: &Path, n: u32) -> PathBuf {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("settings");
    if n <= 1 {
        path.with_file_name(format!("{stem}.bad.toml"))
    } else {
        path.with_file_name(format!("{stem}.bad.{n}.toml"))
    }
}

/// The numbers of the copies of `path` already set aside, lowest (oldest) first.
fn bad_numbers(path: &Path) -> Vec<u32> {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("settings");
    let first = format!("{stem}.bad.toml");
    let prefix = format!("{stem}.bad.");
    let Some(entries) = path.parent().and_then(|d| std::fs::read_dir(d).ok()) else {
        return Vec::new();
    };
    let mut numbers: Vec<u32> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|name| {
            if name == first {
                return Some(1);
            }
            let n: u32 = name
                .strip_prefix(&prefix)?
                .strip_suffix(".toml")?
                .parse()
                .ok()?;
            (n >= 2).then_some(n)
        })
        .collect();
    numbers.sort_unstable();
    numbers
}

/// How the original file is set aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aside {
    /// Moved: nothing of it is left at its place.
    Move,
    /// Copied: it stays where it is until it is written over.
    Copy,
}

/// Sets `path` aside under the next free number, then removes the oldest copies beyond
/// [`KEEP_BAD`]. The name it was given, or why it could not be.
pub fn set_aside(path: &Path, how: Aside) -> Result<String, String> {
    let earlier = bad_numbers(path);
    let next = earlier.last().map_or(1, |n| n.saturating_add(1));
    let aside = bad_name(path, next);
    match how {
        Aside::Move => std::fs::rename(path, &aside).map_err(|e| e.to_string())?,
        Aside::Copy => {
            std::fs::copy(path, &aside).map_err(|e| e.to_string())?;
        }
    }
    let surplus = (earlier.len() + 1).saturating_sub(KEEP_BAD);
    for n in earlier.into_iter().take(surplus) {
        let old = bad_name(path, n);
        if let Err(e) = std::fs::remove_file(&old) {
            log::warn!("cannot remove the old copy {}: {e}", old.display());
        }
    }
    Ok(aside
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default())
}

/// `a`, `a and b`, `a, b and c`.
pub fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
