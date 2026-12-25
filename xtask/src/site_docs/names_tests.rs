use super::names::{astray, em_dashes, in_code, of_the_app, on_page, problems, unused, Names};
use super::terms::How;
use super::terms_tests::term;

/// What is said about a page with `text`, an app with `code` and the list `ordinary`.
fn said(text: &str, code: &str, ordinary: &str) -> String {
    let mut names = Names::new();
    on_page(&mut names, "docs/a.md", text);
    in_code(&mut names, "app.rs", code);
    let terms = [
        term("Light Bridge", &[], How::N, "lamp.md"),
        term("cue", &["Cue list"], How::W, "cues.md"),
        term("window", &[], How::H, "mask.md"),
    ];
    problems(&names, ordinary, &terms).join("\n")
}

#[test]
fn a_bold_or_italic_name_is_a_term_holds_one_or_is_ordinary() {
    let page = "Press **Light Bridge**, *Add cue*, **Window** and\n*Wash wall...*.\n";
    let why = said(page, "", "");
    assert!(
        why.starts_with("docs/a.md:2: nothing says what \"Wash wall...\" is."),
        "{why}"
    );
    assert!(
        why.contains("docs/terms.json") && why.contains("docs/ordinary-names.txt"),
        "{why}"
    );
    assert_eq!(why.lines().count(), 1, "{why}");
    assert_eq!(said(page, "", "# a button\nWash wall\n"), "");
    // Each step of a menu path is a name.
    let why = said("*Cue list \u{25b8} Wash wall*", "", "");
    assert!(why.contains("\"Wash wall\""), "{why}");
}

#[test]
fn keys_values_and_messages_need_nothing() {
    let page = "**Ctrl+K**, *loud*, **The wall is dark now and it stays dark.**, *Is it?*, \
                *Every wall in the room goes dark at once*, **25**, `Wash wall`\n";
    assert_eq!(said(page, "", ""), "");
}

#[test]
fn a_label_of_the_app_has_a_state_too() {
    let code = "ui.button(\"+ Wash wall...\"); log(\"{n} walls\"); log(\"not a name\");\n\
                #[cfg(test)]\nmod tests { let a = \"Only here\"; }\n";
    let why = said("", code, "");
    assert!(
        why.starts_with("app.rs: nothing says what \"+ Wash wall...\" is."),
        "{why}"
    );
    assert_eq!(why.lines().count(), 1, "{why}");
    assert_eq!(said("", code, "# a button\nwash wall\n"), "");
}

#[test]
fn the_list_of_ordinary_names_cannot_rot() {
    let why = said(
        "*Wash wall*",
        "",
        "Wash wall\n# a button\nGone\nwash wall\nCue\n",
    );
    for want in [
        ":1: \"Wash wall\" has no heading",
        ":3: \"Gone\" is on no page and no screen now",
        ":4: \"wash wall\" stands here twice",
        ":5: \"Cue\" is a term",
    ] {
        assert!(why.contains(want), "{want}\n{why}");
    }
    assert_eq!(why.lines().count(), 4, "{why}");
}

#[test]
fn a_term_is_on_a_page() {
    let terms = [
        term("OSC address", &[], How::W, "osc.md"),
        term("wash", &["flood"], How::H, "wash.md"),
        term("lamp", &[], How::W, "lamp.md"),
    ];
    let why = unused(&terms, &["OSC addresses and a Flood.", "clamps"]);
    assert_eq!(why.len(), 1, "{why:?}");
    assert!(why[0].contains("\"lamp\"") && why[0].contains("docs/lamp.md"));
}

#[test]
fn a_link_whose_words_are_a_term_goes_where_the_term_is_explained() {
    let terms = [term("Light Bridge", &[], How::N, "rig/lamp.md#bridge")];
    let good =
        "[Light Bridge](lamp.md#more) [Light Bridge](../reference/glossary.md#light-bridge) \
                [the Light Bridge card](other.md) [Light Bridge](https://example.com)\n";
    assert_eq!(astray("rig/a.md", good, &terms), Vec::<String>::new());
    let why = astray("rig/a.md", "Text.\n\n[Light Bridge](other.md)\n", &terms);
    assert_eq!(why.len(), 1);
    assert!(
        why[0].starts_with("docs/rig/a.md:3:") && why[0].contains("docs/rig/lamp.md"),
        "{why:?}"
    );
    assert_eq!(astray("rig/a.md", "[Light Bridge](#here)", &terms).len(), 1);
}

#[test]
fn an_em_dash_is_found_however_it_is_written() {
    let text = "fine - so\nnot \u{2014} so\nnor &mdash; so\n";
    let why = em_dashes("docs/a.md", text);
    assert_eq!(why.len(), 2, "{why:?}");
    assert!(why[0].starts_with("docs/a.md:2:"), "{why:?}");
}

#[test]
fn the_real_app_has_names_and_its_tests_have_none() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let names = of_the_app(root).unwrap();
    assert!(names.contains_key("blackout"));
    assert!(names.len() > 500, "{}", names.len());
    // Not "no file with test in its name": `test_shot.rs` is a card of the app, and is read.
    let of_a_test = |file: &str| file.split('/').any(crate::docs::labels::is_for_tests);
    assert!(
        names.values().all(|(_, file)| !of_a_test(file)),
        "{names:?}"
    );
    assert!(names.contains_key("test shot"));
}
