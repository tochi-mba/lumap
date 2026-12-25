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
    let aside = set_aside_from(path, how, next)?;
    let surplus = (earlier.len() + 1).saturating_sub(KEEP_BAD);
    for n in earlier.into_iter().take(surplus) {
        let old = bad_name(path, n);
        if let Err(e) = std::fs::remove_file(&old) {
            log::warn!("cannot remove the old copy {}: {e}", old.display());
        }
    }
    Ok(aside)
}

/// How many names past the first free one are tried before setting aside gives up.
const NAME_TRIES: u32 = 1000;

/// Copies `path` to the first name from number `first` on that does not exist yet, made with
/// `create_new` so a copy another lumap has just made is never written over, and for
/// [`Aside::Move`] removes `path` after. The name it was given.
pub fn set_aside_from(path: &Path, how: Aside, first: u32) -> Result<String, String> {
    use std::io::Write;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut n = first.max(1);
    let (aside, mut file) = loop {
        let aside = bad_name(path, n);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&aside)
        {
            Ok(file) => break (aside, file),
            Err(e)
                if e.kind() == std::io::ErrorKind::AlreadyExists
                    && n < first.saturating_add(NAME_TRIES) =>
            {
                n += 1;
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    if let Err(e) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(&aside);
        return Err(e.to_string());
    }
    if how == Aside::Move {
        if let Err(e) = std::fs::remove_file(path) {
            log::warn!("cannot remove {} after keeping it: {e}", path.display());
        }
    }
    Ok(aside
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default())
}

/// The text of a settings file: a byte-order mark at its start is left out, and bytes that are
/// not UTF-8 become U+FFFD. True when some did, so the keys holding them can be dropped (see
/// [`drop_replaced`]) instead of the whole file.
pub fn decode(bytes: &[u8]) -> (String, bool) {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match String::from_utf8_lossy(bytes) {
        std::borrow::Cow::Borrowed(text) => (text.to_string(), false),
        std::borrow::Cow::Owned(text) => (text, true),
    }
}

/// Whether `value` holds a U+FFFD anywhere: a byte that was not UTF-8.
fn has_replaced(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains('\u{FFFD}'),
        Value::Array(items) => items.iter().any(has_replaced),
        Value::Table(table) => table
            .iter()
            .any(|(key, v)| key.contains('\u{FFFD}') || has_replaced(v)),
        _ => false,
    }
}

/// Takes out of `table` every key, and every entry of a list, holding a byte that was not
/// UTF-8, adding their dotted names (`recent[2]`) to `dropped`. A table is opened, not dropped.
pub fn drop_replaced(table: &mut Table, path: &str, dropped: &mut Vec<String>) {
    let keys: Vec<String> = table.keys().cloned().collect();
    for key in keys {
        let name = format!("{path}{key}");
        if key.contains('\u{FFFD}') {
            table.remove(&key);
            dropped.push(name);
            continue;
        }
        match table.get_mut(&key) {
            Some(Value::Table(inner)) => drop_replaced(inner, &format!("{name}."), dropped),
            Some(Value::Array(items)) if items.iter().any(has_replaced) => {
                let mut place = 0;
                items.retain(|item| {
                    let bad = has_replaced(item);
                    if bad {
                        dropped.push(format!("{name}[{place}]"));
                    }
                    place += 1;
                    !bad
                });
                if items.is_empty() {
                    table.remove(&key);
                }
            }
            Some(value) if has_replaced(value) => {
                table.remove(&key);
                dropped.push(name);
            }
            _ => {}
        }
    }
}

/// `a`, `a and b`, `a, b and c`.
pub fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
