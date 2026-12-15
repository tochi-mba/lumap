use super::markdown::headings;
use super::nav::Nav;
use super::terms::{glossary, ids, problems, read, How, Term};

pub fn term(name: &str, also: &[&str], how: How, goes_to: &str) -> Term {
    Term {
        name: name.into(),
        also: also.iter().map(ToString::to_string).collect(),
        how,
        goes_to: goes_to.into(),
        group: "Words".into(),
        says: format!("What {name} means here."),
        search: Vec::new(),
    }
}

fn nav() -> Nav {
    serde_json::from_str(
        r#"{"about": "test", "left_out": [], "sections": [{"title": "Rig", "description": "", "anchor": "rig", "pages": [
            {"file": "rig/scan.md", "title": "Scan", "description": ""},
            {"file": "reference/glossary.md", "title": "Glossary", "description": ""}]}]}"#,
    )
    .unwrap()
}

#[test]
fn the_glossary_keeps_its_start_and_gets_an_entry_for_each_term() {
    let mut list = vec![
        term("projector", &["Projector"], How::H, "rig/scan.md"),
        term("scan", &["Scan the room"], How::H, "rig/scan.md#aim"),
        term("output", &[], How::H, "reference/glossary.md#projector"),
    ];
    list[1].group = "More".into();
    let page = glossary("# Glossary\n\nBy hand.\n\n## Old\n\ngone\n", &list, &nav());
    assert_eq!(
        page,
        "# Glossary\n\nBy hand.\n\
         \n## Words\n\
         \n### projector\n\nWhat projector means here.\n\nMore about it: [Scan](../rig/scan.md).\n\
         \n## More\n\
         \n### scan\n\nWhat scan means here.\n\nAlso: Scan the room.\n\nMore about it: [Scan](../rig/scan.md#aim).\n\
         \n## Words\n\
         \n### output\n\nWhat output means here.\n\nMore about it: [projector](#projector).\n"
    );
    assert_eq!(glossary(&page, &list, &nav()), page, "made again, the same");
    assert_eq!(ids(&page), ["projector", "scan", "output"]);
}

#[test]
fn a_term_needs_a_place_a_sentence_and_a_spelling_of_its_own() {
    let known = headings("# Scan\n\n## Aim\n");
    let find = |page: &str| (page == "rig/scan.md").then_some(known.as_slice());
    let mut list = vec![
        term("PIN", &[], How::N, "rig/scan.md"),
        term("pin", &["pins"], How::H, "rig/scan.md#aim"),
    ];
    assert_eq!(problems(&list, find), Vec::<String>::new());

    list.push(term("cue", &[], How::W, "rig/gone.md"));
    list.push(term("Cues", &[], How::N, "rig/scan.md#gone"));
    list.push(term("fade", &[], How::W, "rig/scan.md"));
    list[4].says = String::new();
    list.push(term("take", &[], How::H, "rig/scan.md"));
    list[5].says = "word ".repeat(46);
    let why = problems(&list, find).join("\n");
    for want in [
        "\"cue\" goes to rig/gone.md, which is not a page",
        "\"Cues\" goes to #gone, which docs/rig/scan.md does not have",
        "\"Cues\" is spelled \"Cues\", which \"cue\" has too",
        "\"fade\" has no sentence",
        "\"take\" says 46 words",
    ] {
        assert!(why.contains(want), "{want}\n{why}");
    }
    assert_eq!(why.lines().count(), 5, "{why}");
}

#[test]
fn the_list_refuses_a_key_it_does_not_know() {
    assert!(read("[{\"name\": \"a\", \"colour\": \"red\"}]").is_err());
}
