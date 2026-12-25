//! The last net of opening: every number in the show that is still not a number after the
//! named repairs in `repair.rs`, found by walking the show as its file holds it, so a field
//! added later cannot be missed.
//!
//! Each takes the value a file without it opens with (the field's own default), said with the
//! dotted key it sits at. A number the file must hold takes a safe neighbour instead: 1 for a
//! rate, scale or gamma, where 0 would stop the picture or divide by nothing, and 0 for
//! anything else (a place, an offset, a colour part).

use super::Project;
use toml::Value;

/// One step of the way to a number: a key in a table or a place in a list.
#[derive(Clone)]
enum Step {
    Key(String),
    At(usize),
}

/// A number that is not one: where it is, the key a person reads, and what it was.
struct Found {
    path: Vec<Step>,
    key: String,
    was: f64,
}

/// Words in a key that name a number used to multiply or divide by: 0 is never safe for them.
const RATES: [&str; 12] = [
    "speed",
    "gamma",
    "scale",
    "gain",
    "zoom",
    "rate",
    "fps",
    "contrast",
    "brightness",
    "aspect",
    "ratio",
    "factor",
];

/// Puts every number left that is not a number to its default or a safe neighbour and returns
/// a sentence for each. A show with none is untouched.
pub(super) fn not_numbers_left(project: &mut Project) -> Vec<String> {
    let mut copy = project.clone();
    let extra = std::mem::take(&mut copy.extra);
    let Some(mut table) = as_table(&copy) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (k, v) in &table {
        walk(v, &mut vec![Step::Key(k.clone())], k, &mut found);
    }
    if found.is_empty() {
        return Vec::new();
    }
    let mut said = Vec::new();
    for Found { path, key, was } in found {
        let now = match own_default(&table, &path) {
            Some(OwnDefault::Number(d)) => {
                set(&mut table, &path, d);
                shown(d)
            }
            Some(OwnDefault::Unwritten) => {
                remove(&mut table, &path);
                "what a new show has".to_owned()
            }
            None => {
                let d = neighbour(&path);
                set(&mut table, &path, d);
                shown(d)
            }
        };
        said.push(format!(
            "{key} was {was} in the file, not a number: it is {now} now."
        ));
    }
    let Ok(mut mended) = table.try_into::<Project>() else {
        return Vec::new();
    };
    mended.game.adopt_lamps();
    mended.extra = extra;
    *project = mended;
    said
}

/// The show as its file holds it.
fn as_table(project: &Project) -> Option<toml::Table> {
    match Value::try_from(project) {
        Ok(Value::Table(t)) => Some(t),
        _ => None,
    }
}

/// Gathers every float in `v` that is not finite.
fn walk(v: &Value, path: &mut Vec<Step>, key: &str, found: &mut Vec<Found>) {
    match v {
        Value::Float(f) if !f.is_finite() => found.push(Found {
            path: path.clone(),
            key: key.to_owned(),
            was: *f,
        }),
        Value::Table(t) => {
            for (k, x) in t {
                path.push(Step::Key(k.clone()));
                walk(x, path, &format!("{key}.{k}"), found);
                path.pop();
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                let label = x
                    .get("id")
                    .and_then(Value::as_str)
                    .map_or_else(|| i.to_string(), str::to_owned);
                path.push(Step::At(i));
                walk(x, path, &format!("{key}[{label}]"), found);
                path.pop();
            }
        }
        _ => {}
    }
}

/// What a file without a key opens with.
enum OwnDefault {
    /// This number.
    Number(f64),
    /// A default that is not written back (nothing, or the unwritten neutral value).
    Unwritten,
}

/// The value the show opens with when the file leaves this key out; `None` when the file must
/// hold it or the key is a place in a list.
fn own_default(table: &toml::Table, path: &[Step]) -> Option<OwnDefault> {
    if !matches!(path.last(), Some(Step::Key(_))) {
        return None;
    }
    let mut without = table.clone();
    remove(&mut without, path);
    let opened: Project = without.try_into().ok()?;
    let again = as_table(&opened)?;
    match at(&again, path) {
        None => Some(OwnDefault::Unwritten),
        Some(Value::Float(d)) if d.is_finite() => Some(OwnDefault::Number(*d)),
        Some(_) => None,
    }
}

/// 1 for a key that names a rate, scale or gamma, 0 for anything else.
fn neighbour(path: &[Step]) -> f64 {
    let name = path.iter().rev().find_map(|s| match s {
        Step::Key(k) => Some(k.to_ascii_lowercase()),
        Step::At(_) => None,
    });
    let rate = name.is_some_and(|n| RATES.iter().any(|r| n.contains(r)));
    if rate {
        1.0
    } else {
        0.0
    }
}

/// A number as a person would write it: a value stored in 32 bits shows its short form.
fn shown(d: f64) -> String {
    #[allow(clippy::cast_possible_truncation)] // only to see whether it was a 32-bit number
    let narrow = d as f32;
    if f64::from(narrow).to_bits() == d.to_bits() {
        narrow.to_string()
    } else {
        d.to_string()
    }
}

/// The value at `path`.
fn at<'a>(table: &'a toml::Table, path: &[Step]) -> Option<&'a Value> {
    let Some((Step::Key(first), rest)) = path.split_first() else {
        return None;
    };
    let mut v = table.get(first)?;
    for step in rest {
        v = match (step, v) {
            (Step::Key(k), Value::Table(t)) => t.get(k)?,
            (Step::At(i), Value::Array(a)) => a.get(*i)?,
            _ => return None,
        };
    }
    Some(v)
}

/// The value at `path`, to change.
fn at_mut<'a>(table: &'a mut toml::Table, path: &[Step]) -> Option<&'a mut Value> {
    let Some((Step::Key(first), rest)) = path.split_first() else {
        return None;
    };
    let mut v = table.get_mut(first)?;
    for step in rest {
        v = match (step, v) {
            (Step::Key(k), Value::Table(t)) => t.get_mut(k)?,
            (Step::At(i), Value::Array(a)) => a.get_mut(*i)?,
            _ => return None,
        };
    }
    Some(v)
}

/// Puts `d` at `path`.
fn set(table: &mut toml::Table, path: &[Step], d: f64) {
    if let Some(v) = at_mut(table, path) {
        *v = Value::Float(d);
    }
}

/// Takes the key at the end of `path` out of its table.
fn remove(table: &mut toml::Table, path: &[Step]) {
    let Some((Step::Key(last), parent)) = path.split_last() else {
        return;
    };
    if parent.is_empty() {
        table.remove(last);
    } else if let Some(Value::Table(t)) = at_mut(table, parent) {
        t.remove(last);
    }
}
