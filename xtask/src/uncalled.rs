//! Public code that nothing calls: a control that does nothing usually has a finished, tested
//! function behind it that no other code ever uses. The compiler says nothing about a `pub` item
//! of a library, and its own tests keep it looking alive.
//!
//! `cargo xtask check-uncalled` lists every `pub` function, method, struct, enum, union, trait,
//! constant, static and type in `crates/*/src` whose name appears nowhere in production code but
//! where it is declared. It is not part of `cargo xtask ci`.
//!
//! It reads text, not types: a name is a word. It is written to leave used code alone, so what
//! it cannot tell counts as used.
//!
//! What counts as a use: the word anywhere in the code of `crates/` (examples and build scripts
//! too) or `xtask/src`, a path in an attribute's string (serde's `default = "yes"`), a name in
//! the braces of a string (`"{LONGEST}"`), a name renamed by an import, and a trait named by its
//! `impl`. Code for another system is text like any other, so it is read on every system.
//!
//! What does not: comments, other strings, test code (`#[cfg(test)]`, the test files, and the
//! files only a test module declares), an import or a `pub use` (which offers the name again and
//! calls nothing), another declaration of the same name, a field (`x.name`, `name: 1`), and the
//! type an `impl` is for.
//!
//! Only `#[cfg(test)]` marks test code. What is under `#[cfg(any(test, ...))]` is built for
//! others too, so it is a caller, and its own public items are looked at.
//!
//! What it misses, so a clean run does not prove that all is called:
//! - an unused item that shares its name with anything in use: two methods called `label`, or a
//!   local variable of that name;
//! - an item that only calls itself, or that only other unused code calls (it is listed once
//!   its callers are gone);
//! - the methods of a trait, the variants of an enum, fields and modules, which are not looked
//!   at, and names a macro makes (`pub enum $name`).
//!
//! What it may name wrongly: something reached only through a name a macro pastes together, or
//! by code outside this repository. A fake that other crates' tests use is named too: no
//! production code calls it. An item used only through serde (a field's type, a `default`
//! function) is written in the code or in an attribute, so it counts as used. An OSC address is
//! text in a string and is no use by itself: the code that answers it has to name the item.

use crate::docs::labels::{cooked, skip_char_literal};
use crate::prints::production_lines;
use anyhow::{bail, Context};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

/// The words that declare an item that is looked at.
const KINDS: [&str; 8] = [
    "fn", "struct", "enum", "union", "trait", "const", "static", "type",
];

/// What serde calls in a module named by `with = "..."`, without the code ever saying so.
const CALLED_BY_SERDE: [&str; 2] = ["serialize", "deserialize"];

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The names a string literal uses, in brackets so that they stand apart from the code around
/// them: a whole path in an attribute, and what stands in the braces of any string.
fn names_in(text: &str, attribute: bool) -> String {
    let mut out = String::new();
    if attribute && !text.is_empty() && text.chars().all(|c| is_word(c) || c == ':') {
        out.push('(');
        out.push_str(text);
        out.push(')');
        return out;
    }
    for after in text.split('{').skip(1) {
        let Some((inside, _)) = after.split_once('}') else {
            continue;
        };
        if !inside.contains(char::is_whitespace) {
            out.push('(');
            out.extend(inside.chars().map(|c| if is_word(c) { c } else { ' ' }));
            out.push(')');
        }
    }
    out
}

/// Rust `source` without its comments and literals, line for line, with the names its strings
/// use ([`names_in`]) left in their place.
fn code(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    // How many `[` are open since the `#[` of an attribute.
    let mut attribute = 0_usize;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let end = match c {
            '/' if next == Some('/') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            '/' if next == Some('*') => {
                let mut j = i + 2;
                while j + 1 < chars.len() && !(chars[j] == '*' && chars[j + 1] == '/') {
                    j += 1;
                }
                j + 2
            }
            '"' => {
                let (text, close) = cooked(&chars, i + 1);
                out.push_str(&names_in(&text, attribute > 0));
                close + 1
            }
            'r' if starts_raw(&chars, i) => {
                let hashes = hashes_at(&chars, i + 1);
                let start = i + 1 + hashes + 1;
                let close = (start..chars.len())
                    .find(|&j| chars[j] == '"' && hashes_at(&chars, j + 1) >= hashes)
                    .unwrap_or(chars.len());
                let text: String = chars[start..close].iter().collect();
                out.push_str(&names_in(&text, attribute > 0));
                close + 1 + hashes
            }
            '\'' => {
                let past = skip_char_literal(&chars, i);
                if past == i + 1 {
                    // A lifetime: the mark stays, so that its name is not read as a word.
                    out.push(c);
                }
                past
            }
            _ => {
                match c {
                    '[' if attribute > 0 || out.ends_with('#') || out.ends_with("#!") => {
                        attribute += 1;
                    }
                    ']' => attribute = attribute.saturating_sub(1),
                    _ => {}
                }
                out.push(c);
                i += 1;
                continue;
            }
        };
        let end = end.min(chars.len());
        out.extend(chars[i..end].iter().filter(|c| **c == '\n'));
        i = end;
    }
    out
}

/// How many `#` stand in a row from `at`.
fn hashes_at(chars: &[char], at: usize) -> usize {
    chars.iter().skip(at).take_while(|c| **c == '#').count()
}

/// Whether the `r` at `at` opens a raw string (`r"`, `r#"`, `br"`), not a word that ends in r
/// or a raw name (`r#type`).
fn starts_raw(chars: &[char], at: usize) -> bool {
    let before = &chars[..at];
    let before = before.strip_suffix(&['b']).unwrap_or(before);
    !before.last().is_some_and(|c| is_word(*c))
        && chars.get(at + 1 + hashes_at(chars, at + 1)) == Some(&'"')
}

/// The words of a line and where each starts.
fn words(line: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(start) = line[from..].find(is_word).map(|at| from + at) {
        let end = line[start..]
            .find(|c: char| !is_word(c))
            .map_or(line.len(), |len| start + len);
        out.push((start, &line[start..end]));
        from = end;
    }
    out
}

/// Whether a line starts with a bare `pub`, and the line after its visibility.
fn visibility(line: &str) -> (bool, &str) {
    let line = line.trim_start();
    if let Some(rest) = line.strip_prefix("pub ") {
        return (true, rest);
    }
    let limited = line
        .strip_prefix("pub(")
        .and_then(|rest| rest.split_once(") "));
    (false, limited.map_or(line, |(_, rest)| rest))
}

/// The kind and the name of the `pub` item a line declares. `pub(crate)` and private items are
/// the compiler's to watch.
fn public_item(line: &str) -> Option<(&str, &str)> {
    let (true, rest) = visibility(line) else {
        return None;
    };
    let mut parts = rest.split_whitespace();
    let mut kind = parts.next()?;
    let mut name = parts.next()?;
    // `pub const unsafe fn name`: the last of these words is the kind.
    while matches!(kind, "async" | "unsafe") || matches!(name, "async" | "unsafe" | "fn") {
        kind = name;
        name = parts.next()?;
    }
    let name = name.split(|c: char| !is_word(c)).next()?;
    (KINDS.contains(&kind) && !name.is_empty()).then_some((kind, name))
}

/// Whether the word after `before` is being declared (`fn `, `struct `, `mod `).
fn declares(before: &str) -> bool {
    let trimmed = before.trim_end();
    trimmed.len() < before.len()
        && KINDS.iter().chain(&["mod"]).any(|kind| {
            trimmed.strip_suffix(kind).is_some_and(|rest| {
                // Not a longer word, `&'static Name` or `*const Name`.
                !rest.ends_with(|c: char| is_word(c) || c == '\'' || c == '*')
            })
        })
}

/// Where the name of the type an `impl` line is for starts.
fn own_type(line: &str) -> Option<usize> {
    let rest = line.trim_start().strip_prefix("impl")?;
    if !rest.starts_with([' ', '<']) {
        return None;
    }
    let at = if let Some(at) = line.rfind(" for ") {
        at + " for ".len()
    } else if !line.contains('{') {
        // `impl Paper` with its `for Sheet` on the next line: the first may be a trait.
        return None;
    } else if rest.starts_with(' ') {
        line.len() - rest.len() + 1
    } else {
        line.find("> ")? + 2
    };
    let path = line[at..]
        .split(|c: char| !is_word(c) && c != ':')
        .next()
        .unwrap_or_default();
    Some(at + path.rfind(':').map_or(0, |colon| colon + 1))
}

/// The words of a line of production code that use what they name. `import` says that the line
/// is part of a `use`.
fn used(line: &str, import: bool) -> Vec<&str> {
    let own = own_type(line);
    let mut out = Vec::new();
    for (start, word) in words(line) {
        let before = &line[..start];
        let after = &line[start + word.len()..];
        let path = after.starts_with("::");
        let read_field =
            before.ends_with('.') && !before.ends_with("..") && !path && !after.starts_with('(');
        let named_field =
            word.starts_with(|c: char| c.is_ascii_lowercase()) && after.starts_with(':') && !path;
        let renamed = after
            .strip_prefix(" as ")
            .is_some_and(|name| !name.starts_with('_'));
        let only_imported = import && !path && !renamed;
        if own != Some(start)
            && !before.ends_with('\'')
            && !declares(before)
            && !read_field
            && !named_field
            && !only_imported
        {
            out.push(word);
        }
    }
    out
}

/// The first line of what the attributes at the start of `lines` belong to.
fn after_attributes<'a>(lines: &[&'a str]) -> &'a str {
    let mut open = 0_usize;
    for &line in lines {
        let start = line.trim_start();
        if open == 0 && !start.is_empty() && !start.starts_with("#[") {
            return line;
        }
        open = (open + line.matches('[').count()).saturating_sub(line.matches(']').count());
    }
    ""
}

/// Whether a line starts a field (`pub name: Type,`) or a variant (`Name,`), not an item.
fn field_or_variant(line: &str) -> bool {
    let (_, rest) = visibility(line);
    let after = rest.trim_start_matches(is_word);
    rest.starts_with(|c: char| c.is_ascii_uppercase())
        || (after.len() < rest.len() && after.starts_with(':') && !after.starts_with("::"))
}

/// `code` without the `#[cfg(test)]` of a field or a variant. [`production_lines`] looks for the
/// braces of an item after that mark, and would leave out the `impl` that follows the type.
fn without_test_fields(code: &str) -> String {
    let lines: Vec<&str> = code.lines().collect();
    let mut out = String::with_capacity(code.len());
    for (at, line) in lines.iter().enumerate() {
        let of_a_field =
            line.trim() == "#[cfg(test)]" && field_or_variant(after_attributes(&lines[at + 1..]));
        if !of_a_field {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

/// Reads every `.rs` file under `folder` as [`code`], by its path from `dir`.
fn read(dir: &Path, folder: &str, files: &mut BTreeMap<String, String>) -> anyhow::Result<()> {
    let folder = dir.join(folder);
    if !folder.exists() {
        return Ok(());
    }
    let mut stack = vec![folder];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).with_context(|| format!("reading {}", d.display()))? {
            let path = entry?.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "target") {
                    stack.push(path);
                }
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let rel = path
                .strip_prefix(dir)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let src = std::fs::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            files.insert(rel, without_test_fields(&code(&src)));
        }
    }
    Ok(())
}

/// The files that `mod name;` in the file `rel` may mean. A `#[path]` is not read: the test
/// files named by one are known by their own names.
fn module_files(rel: &str, name: &str) -> [String; 2] {
    let (folder, file) = rel.rsplit_once('/').unwrap_or(("", rel));
    let stem = file.strip_suffix(".rs").unwrap_or(file);
    let base = if matches!(stem, "mod" | "lib" | "main") {
        folder.to_string()
    } else {
        format!("{folder}/{stem}")
    };
    [format!("{base}/{name}.rs"), format!("{base}/{name}/mod.rs")]
}

/// The files that hold tests: by their names, and those that only test code declares
/// (`#[cfg(test)] mod drawn_room;`).
fn test_files(files: &BTreeMap<String, String>) -> BTreeSet<String> {
    let mut tests: BTreeSet<String> = files
        .keys()
        .filter(|rel| crate::is_test_only_rs(rel))
        .cloned()
        .collect();
    // Each module declared: in which file, whether in test code, and the files it may be.
    let mut modules = Vec::new();
    for (rel, code) in files {
        let production: HashSet<usize> = production_lines(code).iter().map(|l| l.0).collect();
        for (idx, line) in code.lines().enumerate() {
            let name = visibility(line)
                .1
                .strip_prefix("mod ")
                .and_then(|rest| rest.trim_end().strip_suffix(';'));
            if let Some(name) = name {
                let for_tests = !production.contains(&(idx + 1));
                modules.push((rel, for_tests, module_files(rel, name)));
            }
        }
    }
    loop {
        let before = tests.len();
        for (rel, for_tests, targets) in &modules {
            if *for_tests || tests.contains(*rel) {
                tests.extend(targets.iter().filter(|f| files.contains_key(*f)).cloned());
            }
        }
        if tests.len() == before {
            return tests;
        }
    }
}

/// Every public item under `dir/crates` that no production code names, as
/// `path:line: pub kind name`.
pub fn check(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut files = BTreeMap::new();
    read(dir, "crates", &mut files)?;
    read(dir, "xtask/src", &mut files)?;
    let tests = test_files(&files);
    let mut in_use: HashSet<&str> = CALLED_BY_SERDE.into_iter().collect();
    let mut items = Vec::new();
    for (rel, code) in files.iter().filter(|(rel, _)| !tests.contains(*rel)) {
        let library = rel.starts_with("crates/") && rel.contains("/src/");
        let mut import = false;
        for (number, line) in production_lines(code) {
            if let Some((kind, name)) = public_item(line).filter(|_| library) {
                items.push((rel, number, kind, name));
            }
            import |= visibility(line).1.starts_with("use ");
            in_use.extend(used(line, import));
            if line.contains(';') {
                import = false;
            }
        }
    }
    Ok(items
        .into_iter()
        .filter(|(_, _, _, name)| !in_use.contains(name))
        .map(|(rel, number, kind, name)| format!("{rel}:{number}: pub {kind} {name}"))
        .collect())
}

/// Fails when a public item has no use outside tests.
pub fn run(dir: &Path) -> anyhow::Result<()> {
    let bad = check(dir)?;
    if !bad.is_empty() {
        bail!(
            "{} public items that no code outside tests uses: call it, make it private, or \
             remove it:\n{}",
            bad.len(),
            bad.join("\n")
        );
    }
    println!("==> every public item is used outside tests");
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "uncalled_tests.rs"]
mod tests;
