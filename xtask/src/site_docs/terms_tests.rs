use super::markdown::headings;
use super::nav::{Entry, Nav};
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
    let page = glossary(
        "# Glossary\n\nBy hand.\n\n## Old\n\ngone\n",
        &list,
        &nav(),
        &[],
    );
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
    assert_eq!(
        glossary(&page, &list, &nav(), &[]),
        page,
        "made again, the same"
    );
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

#[test]
fn an_entry_names_the_pages_that_use_its_word() {
    let pages: Vec<String> = (1..=9)
        .map(|n| format!("{{\"file\": \"p{n}.md\", \"title\": \"P{n}\", \"description\": \"\"}}"))
        .collect();
    let nav: Nav = serde_json::from_str(&format!(
        "{{\"about\": \"\", \"left_out\": [], \"sections\": [{{\"title\": \"S\", \"description\": \"\", \"anchor\": \"s\", \"pages\": [{}]}}]}}",
        pages.join(",")
    ))
    .unwrap();
    let all: Vec<&Entry> = nav.pages().map(|(_, e)| e).collect();
    let list = [
        term("scan", &[], How::W, "p1.md"),
        term("GO", &[], How::N, "p2.md"),
        term("window", &[], How::H, "p3.md"),
    ];
    let page = glossary(
        "# G",
        &list,
        &nav,
        &[all.clone(), vec![all[1], all[8]], vec![all[2]]],
    );
    assert!(
        page.contains(
            "More about it: [P1](../p1.md).\n\nUsed on: [P2](../p2.md), [P3](../p3.md), \
             [P4](../p4.md), [P5](../p5.md), [P6](../p6.md), [P7](../p7.md).\n\n<details>\n\
             <summary>and 2 more</summary>\n\n[P8](../p8.md), [P9](../p9.md).\n\n</details>\n"
        ),
        "{page}"
    );
    assert!(page.contains("[P2](../p2.md).\n\nUsed on: [P9](../p9.md).\n"));
    assert!(
        page.ends_with("[P3](../p3.md).\n"),
        "only where it is explained: {page}"
    );
}

#[test]
fn a_spelling_for_the_search_is_no_other_term() {
    let known = headings("# Scan\n");
    let mut list = vec![
        term("blackout", &[], How::W, "rig/scan.md"),
        term("seam", &[], How::W, "rig/scan.md"),
    ];
    list[0].search = vec!["dark".into()];
    assert_eq!(problems(&list, |_| Some(&known)), Vec::<String>::new());
    list[0].search.push("Seams".into());
    let why = problems(&list, |_| Some(&known)).join("\n");
    assert!(
        why.contains("\"blackout\" is found by \"Seams\", which is \"seam\""),
        "{why}"
    );
}
