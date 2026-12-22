//! Which lines of the workspace are test code, read from the source itself.
//!
//! The coverage report does not say it: it lists a file's test module beside the code it
//! tests. Test code here is everything under `#[cfg(test)]`: an item in a file, a module kept
//! in a file of its own (and everything below it), and a file that starts with
//! `#![cfg(test)]`. A crate's `tests` folder is test code too. Code that a test build and a real
//! one share, such as `#[cfg(any(windows, test))]`, is production code.

use anyhow::{ensure, Context};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Every Rust file of the workspace: workspace-relative path with forward slashes, and text.
pub type Sources = BTreeMap<String, String>;

/// Reads every Rust file under `crates/` and `xtask/`.
pub fn read_sources(root: &Path) -> anyhow::Result<Sources> {
    let mut sources = Sources::new();
    let mut stack = vec![root.join("crates"), root.join("xtask")];
    while let Some(dir) = stack.pop() {
        for entry in
            std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))?
        {
            let path = entry?.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "target") {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                let name = path
                    .strip_prefix(root)?
                    .to_string_lossy()
                    .replace('\\', "/");
                let text = std::fs::read_to_string(&path)
                    .with_context(|| format!("reading {}", path.display()))?;
                sources.insert(name, text);
            }
        }
    }
    Ok(sources)
}

/// The test code of a set of sources.
#[derive(Debug, Default)]
pub struct TestCode {
    /// Files that are test code from end to end.
    files: BTreeSet<String>,
    /// Folders (ending in `/`) with nothing but test code in them.
    folders: BTreeSet<String>,
    /// First and last line (from 1) of each test item in the other files.
    ranges: BTreeMap<String, Vec<(u64, u64)>>,
}

impl TestCode {
    /// Finds the test code of `sources`. Fails on a test module whose file is not there, so
    /// that test code is never taken for production code without a word.
    pub fn find(sources: &Sources) -> anyhow::Result<Self> {
        let mut found = Self::default();
        // Test files whose own modules are still to be followed, with the folder those are
        // looked for in.
        let mut follow: Vec<(String, String)> = Vec::new();
        for (path, text) in sources {
            let folder = module_folder(path);
            let scan = scan(text);
            if scan.whole_file {
                found.files.insert(path.clone());
                follow.push((path.clone(), folder.clone()));
            }
            for item in scan.items {
                let ranges = found.ranges.entry(path.clone()).or_default();
                ranges.push((item.first, item.last));
                match item.module {
                    Some(module) if module.inline => {
                        found.folders.insert(format!("{folder}{}/", module.name));
                    }
                    Some(module) => {
                        follow.push(found.add(sources, path, &folder, &module)?);
                    }
                    None => {}
                }
            }
        }
        let mut followed = BTreeSet::new();
        while let Some((path, folder)) = follow.pop() {
            if followed.insert(path.clone()) {
                for module in scan(&sources[&path]).modules {
                    follow.push(found.add(sources, &path, &folder, &module)?);
                }
            }
        }
        found.refuse_shared_files(sources)?;
        Ok(found)
    }

    /// Fails when production code declares a module whose file was taken for test code, such as
    /// one that `#[path]` names from both sides: leaving it out would flatter the number.
    fn refuse_shared_files(&self, sources: &Sources) -> anyhow::Result<()> {
        for (path, text) in sources.iter().filter(|(p, _)| !self.is_test_file(p)) {
            let folder = module_folder(path);
            for module in scan(text).modules {
                let file = match &module.path {
                    Some(at) => join(parent(path), at),
                    None => module_file(sources, &folder, &module.name),
                };
                ensure!(
                    !self.is_test_file(&file),
                    "{path}: the module `{}` is production code here, but {file} is also declared \
                     as test code: give the tests a file of their own",
                    module.name
                );
            }
        }
        Ok(())
    }

    /// Adds the file of `module`, declared in `path`, whose modules are looked for in
    /// `folder`. Gives that file and the folder its own modules are looked for in.
    fn add(
        &mut self,
        sources: &Sources,
        path: &str,
        folder: &str,
        module: &Module,
    ) -> anyhow::Result<(String, String)> {
        let (file, inside) = if let Some(at) = &module.path {
            // A file named by a path keeps its modules beside it, not in a folder of its own.
            let file = join(parent(path), at);
            let beside = parent(&file).to_string();
            (file, beside)
        } else {
            let inside = format!("{folder}{}/", module.name);
            self.folders.insert(inside.clone());
            (module_file(sources, folder, &module.name), inside)
        };
        ensure!(
            sources.contains_key(&file),
            "{path}: the file of the test module `{}` was not found (looked for {file})",
            module.name
        );
        self.files.insert(file.clone());
        Ok((file, inside))
    }

    /// True when all of `path` is test code.
    pub fn is_test_file(&self, path: &str) -> bool {
        self.files.contains(path)
            || is_tests_folder_of_a_crate(path)
            || self.folders.iter().any(|f| path.starts_with(f.as_str()))
    }

    /// True when `line` (from 1) of `path` is test code.
    pub fn is_test_line(&self, path: &str, line: u64) -> bool {
        self.ranges
            .get(path)
            .is_some_and(|r| r.iter().any(|&(a, b)| (a..=b).contains(&line)))
    }
}

/// True for `crates/x/tests/..` and `xtask/tests/..`, which cargo builds for tests alone. A
/// folder of that name under `src` is test code only when what declares it says so.
fn is_tests_folder_of_a_crate(path: &str) -> bool {
    let mut parts = path.split('/');
    if parts.next() == Some("crates") {
        parts.next();
    }
    parts.next() == Some("tests")
}

/// The folder of `path`, ending in `/`.
fn parent(path: &str) -> &str {
    path.rfind('/').map_or("", |i| &path[..=i])
}

/// The folder in which the modules that `path` declares are looked for, ending in `/`.
fn module_folder(path: &str) -> String {
    let folder = parent(path);
    match path[folder.len()..].trim_end_matches(".rs") {
        "mod" | "lib" | "main" => folder.to_string(),
        stem => format!("{folder}{stem}/"),
    }
}

/// The file of module `name` declared where modules are looked for in `folder`.
fn module_file(sources: &Sources, folder: &str, name: &str) -> String {
    let nested = format!("{folder}{name}/mod.rs");
    if sources.contains_key(&nested) {
        nested
    } else {
        format!("{folder}{name}.rs")
    }
}

/// `path` seen from `folder`, with `.` and `..` taken out.
fn join(folder: &str, path: &str) -> String {
    let mut parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// A module declaration.
#[derive(Debug, PartialEq, Eq)]
struct Module {
    name: String,
    /// `mod x { .. }` rather than `mod x;`.
    inline: bool,
    /// What `#[path = ".."]` says.
    path: Option<String>,
}

/// One item under `#[cfg(test)]`.
#[derive(Debug, PartialEq, Eq)]
struct Item {
    first: u64,
    last: u64,
    module: Option<Module>,
}

#[derive(Debug, Default)]
struct Scan {
    whole_file: bool,
    items: Vec<Item>,
    /// The other modules kept in files of their own.
    modules: Vec<Module>,
}

/// Finds the items of `text` that only a test build has, and the modules it declares.
fn scan(text: &str) -> Scan {
    let code = code_only(text);
    let mut out = Scan::default();
    let mut at = 0;
    while at < code.len() {
        let first = at;
        let mut test = false;
        let mut path = None;
        // All the attributes of one item.
        while let Some((end, inner)) = attribute(&code, at) {
            let words: String = code[at..end]
                .iter()
                .filter(|b| !b.is_ascii_whitespace())
                .map(|&b| char::from(b))
                .collect();
            let rule = words.trim_start_matches(['#', '!']);
            let is_test = is_test_rule(rule);
            if inner {
                // Further down, `#![cfg(test)]` speaks for the module it is in, not the file.
                out.whole_file |= is_test && code[..first].iter().all(u8::is_ascii_whitespace);
            } else {
                test |= is_test;
                if rule.starts_with("[path=") {
                    path = text[at..end].split('"').nth(1).map(str::to_string);
                }
            }
            at = skip_space(&code, end);
        }
        let module = module_at(&code, at).map(|(name, inline)| Module { name, inline, path });
        if test {
            let end = item_end(&code, at);
            out.items.push(Item {
                first: line_of(&code, first),
                last: line_of(&code, end.saturating_sub(1)),
                module,
            });
            at = end;
        } else if let Some(module) = module.filter(|m| !m.inline) {
            out.modules.push(module);
            at = item_end(&code, at);
        } else {
            at += word(&code, at).len().max(1);
        }
    }
    out
}

/// True for `[cfg(test)]` and for `[cfg(all(..))]` with `test` among what it asks for.
fn is_test_rule(rule: &str) -> bool {
    rule == "[cfg(test)]"
        || rule.starts_with("[cfg(all(test,")
        || rule.strip_prefix("[cfg(all(").is_some_and(|r| {
            // Inside `any(..)` or `not(..)` the word means something else.
            !r.contains("any(")
                && !r.contains("not(")
                && (r.contains(",test,") || r.contains(",test)"))
        })
}

/// The end of the attribute that starts at `at`, and whether it is an inner one (`#![..]`).
fn attribute(code: &[u8], at: usize) -> Option<(usize, bool)> {
    let rest = code.get(at..)?;
    let inner = rest.starts_with(b"#![");
    if !inner && !rest.starts_with(b"#[") {
        return None;
    }
    let mut depth = 0_i32;
    for (i, b) in rest.iter().enumerate() {
        match b {
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some((at + i + 1, inner));
                }
            }
            _ => {}
        }
    }
    None
}

/// The end (exclusive) of the item, statement, field or argument that starts at `at`.
fn item_end(code: &[u8], at: usize) -> usize {
    // A comma ends a field or an argument, but not an item: `fn f<A, B>()`.
    let comma_ends = !matches!(
        word(code, at),
        b"pub"
            | b"mod"
            | b"fn"
            | b"use"
            | b"impl"
            | b"struct"
            | b"enum"
            | b"trait"
            | b"type"
            | b"const"
            | b"static"
            | b"async"
            | b"extern"
            | b"let"
    ) || is_public_field(code, at);
    // `let x = if a { b } else { c };` goes on after a brace; everything else ends there.
    let brace_ends = word(code, at) != b"let";
    let mut depth = 0_i32;
    for (i, b) in code.iter().enumerate().skip(at) {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth < 0 {
                    return i;
                }
                let goes_on = word(code, skip_space(code, i + 1)) == b"else";
                if depth == 0 && *b == b'}' && brace_ends && !goes_on {
                    return i + 1;
                }
            }
            b';' if depth == 0 => return i + 1,
            b',' if depth == 0 && comma_ends => return i + 1,
            _ => {}
        }
    }
    code.len()
}

/// True for `pub name: Type` and `pub(crate) name: Type`.
fn is_public_field(code: &[u8], at: usize) -> bool {
    let Some(at) = after_visibility(code, at) else {
        return false;
    };
    let name = word(code, at);
    let next = skip_space(code, at + name.len());
    !name.is_empty() && code.get(next) == Some(&b':') && code.get(next + 1) != Some(&b':')
}

/// Where the item at `at` goes on after its `pub` or `pub(..)`, when it has one.
fn after_visibility(code: &[u8], at: usize) -> Option<usize> {
    if word(code, at) != b"pub" {
        return None;
    }
    let next = skip_space(code, at + 3);
    if code.get(next) == Some(&b'(') {
        let close = code[next..].iter().position(|&b| b == b')')?;
        return Some(skip_space(code, next + close + 1));
    }
    Some(next)
}

/// The name of the module declared at `at`, and whether its body follows.
fn module_at(code: &[u8], at: usize) -> Option<(String, bool)> {
    let at = after_visibility(code, at).unwrap_or(at);
    if word(code, at) != b"mod" {
        return None;
    }
    let start = skip_space(code, at + 3);
    let name = word(code, start);
    let inline = match code.get(skip_space(code, start + name.len()))? {
        b'{' => true,
        b';' => false,
        _ => return None,
    };
    Some((String::from_utf8_lossy(name).into_owned(), inline))
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The word that starts at `at` (empty when none does).
fn word(code: &[u8], at: usize) -> &[u8] {
    let rest = code.get(at..).unwrap_or_default();
    &rest[..rest.iter().position(|&b| !is_word(b)).unwrap_or(rest.len())]
}

fn skip_space(code: &[u8], at: usize) -> usize {
    at + code
        .get(at..)
        .unwrap_or_default()
        .iter()
        .take_while(|b| b.is_ascii_whitespace())
        .count()
}

/// The line (from 1) of byte `at`.
fn line_of(code: &[u8], at: usize) -> u64 {
    code[..at.min(code.len())].split(|&b| b == b'\n').count() as u64
}

/// `text` with every comment, string and character literal blanked, byte for byte, so that a
/// brace in a string is not taken for code. Line breaks stay.
fn code_only(text: &str) -> Vec<u8> {
    let src = text.as_bytes();
    let mut out = src.to_vec();
    let mut at = 0;
    while at < src.len() {
        let end = literal_end(src, at);
        if let Some(end) = end {
            for b in &mut out[at..end] {
                if *b != b'\n' {
                    *b = b' ';
                }
            }
            at = end;
        } else if is_word(src[at]) {
            // Past the whole word, so the `r` of `for"` is not taken for a raw string.
            at += word(src, at).len();
        } else {
            at += 1;
        }
    }
    out
}

/// The end of the comment, string or character literal that starts at `at`, when one does.
fn literal_end(src: &[u8], at: usize) -> Option<usize> {
    let rest = &src[at..];
    let to_end = |i: Option<usize>| Some(i.map_or(src.len(), |i| at + i));
    if rest.starts_with(b"//") {
        return to_end(rest.iter().position(|&b| b == b'\n'));
    }
    if rest.starts_with(b"/*") {
        let mut depth = 0_i32;
        let mut i = 0;
        while i < rest.len() {
            if rest[i..].starts_with(b"/*") {
                depth += 1;
                i += 2;
            } else if rest[i..].starts_with(b"*/") {
                depth -= 1;
                i += 2;
                if depth == 0 {
                    return Some(at + i);
                }
            } else {
                i += 1;
            }
        }
        return Some(src.len());
    }
    // `r".."`, `r#".."#`, `br".."`, `b".."`, `c".."`.
    let prefix = rest.iter().take_while(|b| b"bcr".contains(b)).count();
    if prefix <= 2 {
        let raw = rest[..prefix].contains(&b'r');
        let hashes = if raw {
            rest[prefix..].iter().take_while(|&&b| b == b'#').count()
        } else {
            0
        };
        let open = prefix + hashes;
        if rest.get(open) == Some(&b'"') {
            let mut close = vec![b'"'];
            close.resize(1 + hashes, b'#');
            let mut i = open + 1;
            while i < rest.len() {
                if !raw && rest[i] == b'\\' {
                    i += 2;
                } else if rest[i..].starts_with(&close) {
                    return Some(at + i + close.len());
                } else {
                    i += 1;
                }
            }
            return Some(src.len());
        }
    }
    if rest[0] == b'\'' {
        if rest.get(1) == Some(&b'\\') {
            // The escaped character may itself be a quote.
            return to_end(rest.iter().skip(3).position(|&b| b == b'\'').map(|i| i + 4));
        }
        // One character of any width, then a quote; anything else is a lifetime.
        let width = std::str::from_utf8(&rest[1..rest.len().min(5)])
            .or_else(|e| std::str::from_utf8(&rest[1..=e.valid_up_to()]))
            .ok()
            .and_then(|s| s.chars().next())
            .map_or(1, char::len_utf8);
        if rest.get(1 + width) == Some(&b'\'') {
            return Some(at + width + 2);
        }
    }
    None
}

#[cfg(test)]
#[path = "test_code_tests.rs"]
mod tests;
