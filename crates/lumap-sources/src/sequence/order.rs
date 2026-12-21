//! The order of a folder's frames: the way a person counts, so `frame2` comes before `frame10`.

use std::cmp::Ordering;
use std::path::Path;

/// Compares two files by name: runs of digits as numbers (however long, so a date and time in
/// a name is one number), everything else letter by letter without regard to capitals. Names
/// that count the same (`a1`, `a01`) fall back to their exact spelling, so the order never
/// depends on how the folder was read.
pub(crate) fn by_number(a: &Path, b: &Path) -> Ordering {
    let name = |p: &Path| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    let (a_name, b_name) = (name(a), name(b));
    natural(&a_name, &b_name).then_with(|| a_name.cmp(&b_name))
}

fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let (Some(x), Some(y)) = (a.chars().next(), b.chars().next()) else {
            return a.len().cmp(&b.len());
        };
        let order = if x.is_ascii_digit() && y.is_ascii_digit() {
            let (m, n) = (digits(&mut a), digits(&mut b));
            // The longer number is the bigger one; of two as long, the first digit says.
            m.len().cmp(&n.len()).then_with(|| m.cmp(n))
        } else {
            a = &a[x.len_utf8()..];
            b = &b[y.len_utf8()..];
            x.to_lowercase().cmp(y.to_lowercase())
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

/// Takes the digits `rest` starts with off it, without their leading zeros.
fn digits<'a>(rest: &mut &'a str) -> &'a str {
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    let (run, after) = rest.split_at(end);
    *rest = after;
    run.trim_start_matches('0')
}
