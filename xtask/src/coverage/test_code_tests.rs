//! Tests of telling test code from production code.
#![allow(clippy::unwrap_used)]

use super::*;

fn ranges(text: &str) -> Vec<(u64, u64)> {
    scan(text).items.iter().map(|i| (i.first, i.last)).collect()
}

fn sources(files: &[(&str, &str)]) -> Sources {
    files
        .iter()
        .map(|(p, t)| ((*p).to_string(), (*t).to_string()))
        .collect()
}

#[test]
fn a_test_module_ends_at_its_own_brace() {
    // Braces in strings, comments, characters and raw strings are not code.
    let text = r##"fn a() {}
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    const A: &str = "}";
    const B: char = '}'; // }
    const C: &str = r#"
}
"} "#;
    /* } /* } */ } */
    fn t<'a>(x: &'a str) -> char { '\'' }
    const D: &[u8] = b"\"}";
}
fn b() {}
"##;
    assert_eq!(ranges(text), [(2, 13)]);
}

#[test]
fn every_kind_of_test_item_ends_where_it_ends() {
    let text = "\
#[cfg(test)]
use std::{
    fmt,
};
#[cfg(test)]
pub(crate) fn pair<A, B>(a: A, b: B) -> [u8; 2]
where
    A: Copy,
{
    [0, 1]
}
struct S {
    #[cfg(test)]
    pub fake: Option<u8>,
    real: u8,
}
fn f() {
    let s = S {
        #[cfg(test)]
        fake: None,
        real: 1,
    };
    #[cfg(test)]
    let x = if s.real > 0 { 1 } else {
        2
    };
    #[cfg(test)]
    if x > 0 {
        g();
    } else {
        h();
    }
    call(#[cfg(test)] 1);
    real();
}
";
    assert_eq!(
        ranges(text),
        [
            (1, 4),
            (5, 11),
            (13, 14),
            (19, 20),
            (23, 26),
            (27, 32),
            (33, 33)
        ]
    );
}

#[test]
fn code_a_real_build_shares_is_production_code() {
    assert!(ranges("#[cfg(any(windows, test))]\nfn a() {}\n").is_empty());
    assert!(ranges("#[cfg(not(test))]\nfn a() {}\n").is_empty());
    assert!(ranges("// #[cfg(test)]\nconst A: &str = \"#[cfg(test)]\";\n").is_empty());
    for production in [
        "#[cfg(any(test, feature = \"kit\"))]\nmod kit {}\n",
        "#[cfg(all(unix, not(test)))]\nfn a() {}\n",
        "#[cfg(all(unix, any(windows, test)))]\nfn a() {}\n",
        "#[cfg_attr(test, allow(dead_code))]\nfn a() {}\n",
        "#[cfg_attr(not(test), allow(dead_code))]\nfn a() {}\n",
        "/* #[cfg(test)] */ fn a() {}\n",
        "const A: &str = r#\"\n#[cfg(test)]\n\"#;\nfn a() {}\n",
        "mod tests {\n    fn a() {}\n}\n",
    ] {
        assert!(ranges(production).is_empty(), "{production}");
        assert!(!scan(production).whole_file, "{production}");
    }
    assert_eq!(ranges("#[cfg(all(test, windows))]\nfn a() {}\n"), [(1, 2)]);
    assert_eq!(ranges("#[cfg(all(unix, test))]\nfn a() {}\n"), [(1, 2)]);
}

#[test]
fn one_test_item_leaves_what_is_around_it_production_code() {
    // In an impl block, in a nested module, in a macro, and before braces in characters.
    let text = "\
impl A {
    fn real() -> char { '{' }
    #[cfg(test)]
    fn fake() -> (char, u8) { ('{', b'{') }
    fn also_real() -> &'static str { \"{{\" }
}
mod outer {
    #[cfg(test)]
    mod tests {
        fn t() {}
    }
    fn real() {}
}
macro_rules! m {
    () => {
        #[cfg(test)]
        fn t() {}
        fn real() {}
    };
}
fn last() {}
";
    assert_eq!(ranges(text), [(3, 4), (8, 11), (16, 17)]);
}

#[test]
fn an_inner_attribute_of_a_module_does_not_speak_for_the_file() {
    let inside = "fn real() {}\nmod tests {\n    #![cfg(test)]\n    fn t() {}\n}\n";
    assert!(!scan(inside).whole_file);
    assert!(scan("//! Words.\n#![allow(dead_code)]\n#![cfg(test)]\nfn t() {}\n").whole_file);
}

#[test]
fn a_name_alone_does_not_make_test_code() {
    let sources = sources(&[
        (
            "crates/a/src/lib.rs",
            "mod tests;\nmod light_tests;\n#[cfg(test)]\nmod kit;\n",
        ),
        ("crates/a/src/tests/mod.rs", "mod pattern;"),
        ("crates/a/src/tests/pattern.rs", ""),
        ("crates/a/src/light_tests.rs", ""),
        ("crates/a/src/kit.rs", ""),
        ("crates/a/tests/whole_app.rs", ""),
        ("xtask/tests/run.rs", ""),
    ]);
    let found = TestCode::find(&sources).unwrap();
    let test: Vec<_> = sources.keys().filter(|p| found.is_test_file(p)).collect();
    assert_eq!(
        test,
        [
            "crates/a/src/kit.rs",
            "crates/a/tests/whole_app.rs",
            "xtask/tests/run.rs"
        ]
    );
}

#[test]
fn a_file_that_production_code_uses_too_is_an_error() {
    for real in [
        "#[path = \"kit.rs\"]\nmod shared;\n",
        "#[cfg(not(test))]\nmod kit;\n",
    ] {
        let shared = sources(&[
            ("crates/a/src/lib.rs", "#[cfg(test)]\nmod kit;\nmod real;\n"),
            ("crates/a/src/kit.rs", "fn both() {}\n"),
            ("crates/a/src/real/mod.rs", ""),
            ("crates/a/src/main.rs", real),
        ]);
        let error = TestCode::find(&shared).unwrap_err().to_string();
        assert!(
            error.contains("crates/a/src/main.rs: the module"),
            "{error}"
        );
        assert!(error.contains("crates/a/src/kit.rs"), "{error}");
    }
}

#[test]
fn modules_in_files_of_their_own_are_followed() {
    let sources = sources(&[
        (
            "crates/a/src/lib.rs",
            "mod real;\n#[cfg(test)]\nmod kit;\n#[cfg(test)]\nmod big;\n",
        ),
        ("crates/a/src/kit.rs", "mod part;"),
        ("crates/a/src/kit/part.rs", ""),
        ("crates/a/src/big/mod.rs", "mod part;"),
        ("crates/a/src/big/part.rs", ""),
        (
            "crates/a/src/real.rs",
            "#[cfg(test)]\n#[path = \"real_tests.rs\"]\nmod tests;\n",
        ),
        // A file named by a path keeps its modules beside it.
        (
            "crates/a/src/real_tests.rs",
            "mod beside;\n#[path = \"far/../named.rs\"]\npub mod other_name;\n",
        ),
        ("crates/a/src/beside.rs", ""),
        ("crates/a/src/named.rs", ""),
        ("crates/a/src/whole.rs", "#![cfg(test)]\nfn t() {}\n"),
        ("crates/a/src/other.rs", ""),
    ]);
    let found = TestCode::find(&sources).unwrap();
    let production: Vec<_> = sources.keys().filter(|p| !found.is_test_file(p)).collect();
    assert_eq!(
        production,
        [
            "crates/a/src/lib.rs",
            "crates/a/src/other.rs",
            "crates/a/src/real.rs"
        ]
    );
    assert!(found.is_test_line("crates/a/src/lib.rs", 3));
    assert!(!found.is_test_line("crates/a/src/lib.rs", 1));
}

#[test]
fn a_test_module_without_a_file_is_an_error() {
    let lost = sources(&[("crates/a/src/lib.rs", "#[cfg(test)]\nmod gone;\n")]);
    let error = TestCode::find(&lost).unwrap_err().to_string();
    assert!(
        error.contains("crates/a/src/lib.rs: the file of"),
        "{error}"
    );
}

/// The real tree: every file named as tests is found to be tests by what declares it, and no
/// `#[test]` is left in what counts as production code.
#[test]
fn this_workspace_is_split_cleanly() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let sources = read_sources(&root).unwrap();
    let found = TestCode::find(&sources).unwrap();
    let mut wrong = Vec::new();
    for (path, text) in sources.iter().filter(|(p, _)| p.contains("/src/")) {
        if found.is_test_file(path) {
            continue;
        }
        if path.ends_with("/tests.rs") || path.ends_with("_tests.rs") {
            wrong.push(path.clone());
        }
        let code = String::from_utf8(code_only(text)).unwrap();
        for (i, line) in code.lines().enumerate() {
            let line_number = i as u64 + 1;
            if line.trim_start().starts_with("#[test]") && !found.is_test_line(path, line_number) {
                wrong.push(format!("{path}:{line_number}"));
            }
        }
    }
    assert!(wrong.is_empty(), "taken for production code: {wrong:#?}");
}
