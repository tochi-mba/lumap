//! Small source trees in a temp folder, each read the way the command reads the workspace.

use super::*;

/// What [`check`] says about a tree of `files` (path and text), made in a folder called `name`.
fn found(name: &str, files: &[(&str, &str)]) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("xtask-uncalled-{name}-{}", std::process::id()));
    for (path, text) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let found = check(&dir);
    let failed = run(&dir).is_err();
    std::fs::remove_dir_all(&dir).unwrap();
    let found = found.unwrap();
    assert_eq!(failed, !found.is_empty());
    found
}

const LIB: &str = "crates/a/src/lib.rs";

#[test]
fn a_used_item_passes_and_an_unused_and_a_test_only_one_are_named_with_their_lines() {
    let lib = "\
pub fn used() {}
pub fn unused() {}
/// Only its test calls [`test_only`].
pub fn test_only() {}

#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {
        super::test_only();
    }
}
";
    let app = "fn main() {\n    a::used();\n}\n";
    assert_eq!(
        found("three", &[(LIB, lib), ("crates/b/src/main.rs", app)]),
        [
            "crates/a/src/lib.rs:2: pub fn unused",
            "crates/a/src/lib.rs:4: pub fn test_only",
        ]
    );
}

#[test]
fn a_tree_without_crates_has_nothing_to_name() {
    assert!(found("empty", &[("README.md", "pub fn nothing() {}\n")]).is_empty());
}

#[test]
fn every_kind_of_item_is_looked_at_and_what_is_not_public_is_left_to_the_compiler() {
    let lib = "\
pub const fn a_const_fn() {}
pub async fn an_async_fn() {}
pub struct AStruct;
pub enum AnEnum {}
pub trait ATrait {}
pub const A_CONST: u8 = 1;
pub static A_STATIC: u8 = 1;
pub type AType = u8;
pub(crate) fn for_the_crate() {}
fn private() {}
impl AStruct {
    pub fn a_method(&self) {}
}
";
    let names: Vec<String> = found("kinds", &[(LIB, lib)])
        .iter()
        .filter_map(|line| line.split(": pub ").nth(1).map(str::to_string))
        .collect();
    assert_eq!(
        names,
        [
            "fn a_const_fn",
            "fn an_async_fn",
            "struct AStruct",
            "enum AnEnum",
            "trait ATrait",
            "const A_CONST",
            "static A_STATIC",
            "type AType",
            "fn a_method",
        ]
    );
}

#[test]
fn offering_a_name_again_or_importing_it_is_not_a_use() {
    let lib = "\
mod inner;
pub use inner::{
    offered,
    renamed as other,
    Kind::First,
};
";
    let inner = "\
pub fn offered() {}
pub fn renamed() {}
pub enum Kind {
    First,
}
";
    assert_eq!(
        found("offered", &[(LIB, lib), ("crates/a/src/inner.rs", inner)]),
        ["crates/a/src/inner.rs:1: pub fn offered"]
    );
}

#[test]
fn a_field_a_comment_a_plain_string_and_a_second_declaration_are_not_uses() {
    let lib = "\
pub struct Lamp {
    glow: f32,
}
impl Lamp {
    pub fn glow(&self) -> f32 {
        self.glow
    }
}
impl Shade {
    pub fn glow(&self) {}
}
/* glow() */
fn main() {
    let lamp = Lamp { glow: 1.0 }; // glow()
    say(\"glow\", r#\"the \"glow\" of a lamp\"#, 'g');
}
";
    assert_eq!(
        found("fields", &[(LIB, lib)]),
        [
            "crates/a/src/lib.rs:5: pub fn glow",
            "crates/a/src/lib.rs:10: pub fn glow",
        ]
    );
}

#[test]
fn a_type_that_only_its_own_impl_names_is_unused_and_the_trait_it_has_is_used() {
    let lib = "\
pub trait Paper {}
pub struct Sheet;
impl Paper for Sheet {}
impl<T> Pile<T> {}
pub struct Pile<T>(T);
";
    assert_eq!(
        found("impls", &[(LIB, lib)]),
        [
            "crates/a/src/lib.rs:2: pub struct Sheet",
            "crates/a/src/lib.rs:5: pub struct Pile",
        ]
    );
}

#[test]
fn a_trait_whose_impl_names_its_type_on_the_next_line_is_used() {
    let lib = "\
pub trait Paper<T> {}
pub trait Ink {}
impl<T> Paper<T>
    for Vec<T>
{
}
impl Ink
    for u8
{
}
";
    assert_eq!(found("two-lines", &[(LIB, lib)]), Vec::<String>::new());
}

#[test]
fn a_field_and_a_variant_only_tests_have_do_not_hide_the_code_after_their_type() {
    let lib = "\
struct Seen {
    #[cfg(test)]
    #[allow(
        dead_code
    )]
    pretend: [u8; 3],
}
impl Seen {
    fn look(&self) {
        after_a_field();
    }
}
enum Sign {
    #[cfg(test)]
    Pretend,
}
impl Sign {
    fn read(&self) {
        after_a_variant();
    }
}
pub fn after_a_field() {}
pub fn after_a_variant() {}
#[cfg(test)]
fn helper(
    of: u8,
) {
    only_tests();
}
pub fn only_tests() {}
";
    assert_eq!(
        found("test-fields", &[(LIB, lib)]),
        ["crates/a/src/lib.rs:30: pub fn only_tests"]
    );
}

#[test]
fn code_that_is_also_built_for_others_than_tests_is_a_caller() {
    let lib = "\
#[cfg(any(test, feature = \"test-sandbox\"))]
pub mod stage;
pub fn staged() {}
";
    let stage = "pub fn build() {\n    crate::staged();\n}\n";
    assert_eq!(
        found("sandbox", &[(LIB, lib), ("crates/a/src/stage.rs", stage)]),
        ["crates/a/src/stage.rs:1: pub fn build"]
    );
}

#[test]
fn what_is_used_in_a_way_that_is_easy_to_miss_is_left_alone() {
    let lib = "\
#[derive(Deserialize)]
struct Saved {
    #[serde(default = \"yes\", with = \"crate::hex\")]
    on: bool,
}
pub fn yes() -> bool {
    true
}
pub mod hex {
    pub fn serialize() {}
    pub fn deserialize() {}
}
pub const LONGEST: usize = 9;
pub const WIDTH: usize = 9;
pub const FIRST: usize = 0;
pub const LAST: usize = 9;
pub struct Held;
pub fn passed() {}
pub fn chained(&self) {}
pub fn by_macro() {}
fn main() {
    println!(\"at most {LONGEST}, {0:>WIDTH$}\", 1);
    let all = FIRST..LAST;
    let held: &'static Held = all.map(passed)
        .chained();
    call!(by_macro);
}
";
    assert_eq!(found("subtle", &[(LIB, lib)]), Vec::<String>::new());
}

#[test]
fn quotes_and_braces_in_literals_do_not_hide_the_code_after_them() {
    let lib = "\
pub fn after_all() {}
fn main() {
    let odd = ('\"', '{', '\\'', b'}', br#\"a \" {\"#, \"\\\" {\");
    /* \" { */
    let long = \"one
        two\";
    let quote = '\"';
    after_all();
}
pub fn unused() {}
";
    assert_eq!(
        found("literals", &[(LIB, lib)]),
        ["crates/a/src/lib.rs:10: pub fn unused"]
    );
}

#[test]
fn a_file_only_tests_declare_is_test_code_and_so_is_what_it_declares() {
    let files = [
        (
            LIB,
            "pub fn measured() {}\n#[cfg(test)]\nmod drawn_room;\nmod wall;\n",
        ),
        (
            "crates/a/src/drawn_room.rs",
            "mod deeper;\npub fn drawn() {\n    crate::measured();\n}\n",
        ),
        (
            "crates/a/src/drawn_room/deeper.rs",
            "pub fn deep() {\n    crate::measured();\n}\n",
        ),
        ("crates/a/src/wall.rs", "pub fn wall_size() {}\n"),
        ("crates/a/src/wall_tests.rs", "fn t() { wall_size(); }\n"),
        ("crates/a/tests/whole.rs", "fn t() { a::wall_size(); }\n"),
    ];
    assert_eq!(
        found("declared", &files),
        [
            "crates/a/src/lib.rs:1: pub fn measured",
            "crates/a/src/wall.rs:1: pub fn wall_size",
        ]
    );
}

#[test]
fn an_example_a_build_script_and_xtask_are_callers_and_are_not_looked_at() {
    let files = [
        (
            LIB,
            "pub fn benched() {}\npub fn built() {}\npub fn checked() {}\n",
        ),
        (
            "crates/a/examples/bench.rs",
            "pub fn of_the_example() {}\nfn main() { a::benched(); }\n",
        ),
        ("crates/a/build.rs", "fn main() { built(); }\n"),
        (
            "xtask/src/main.rs",
            "pub fn of_xtask() {}\nfn main() { a::checked(); }\n",
        ),
    ];
    assert_eq!(found("callers", &files), Vec::<String>::new());
}
