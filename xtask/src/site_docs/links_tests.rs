use super::links::{marks, mentions, used, PageOf};
use super::markdown::{headings, render, TermLink};
use super::terms::{How, Term};
use super::terms_tests::term;
use super::tests::Plain;

fn list() -> Vec<Term> {
    vec![
        term("Light Bridge", &[], How::N, "lamp.md#light-bridge"),
        term("gamma", &[], How::W, "colour.md"),
        term("blend gamma", &["Gamma match"], How::W, "blend.md"),
        term("cue", &[], How::W, "cues.md"),
        term("GO", &[], How::N, "cues.md"),
        term("corner pin", &["corner-pin"], How::W, "corner.md"),
        term("window", &[], How::H, "mask.md"),
        term("OSC", &[], How::N, "osc.md"),
    ]
}

/// The page at `file` with its links, each shown as `[words>term]`.
fn linked(file: &str, text: &str, entries: Option<&[String]>) -> String {
    let heads = headings(text);
    let page = PageOf {
        file,
        headings: &heads,
        entries,
    };
    let list = list();
    let links: Vec<TermLink> = marks(text, page, &list)
        .into_iter()
        .map(|m| TermLink {
            open: m.open,
            close: m.close,
            href: String::new(),
            id: list[m.term].name.clone(),
        })
        .collect();
    let body = render(text, &heads, &links, &mut Plain);
    assert_eq!(body.problems, vec![]);
    let mut out = body.html;
    while let Some(start) = out.find("<a class=\"term\"") {
        let id = out[start..].split('"').nth(3).unwrap().to_string();
        let open = start + out[start..].find('>').unwrap() + 1;
        let close = open + out[open..].find("</a>").unwrap();
        let words = out[open..close].to_string();
        out.replace_range(start..close + 4, &format!("[{words}>{id}]"));
    }
    out
}

fn para(text: &str) -> String {
    let out = linked("a.md", text, None);
    out.trim_end().replace("<p>", "").replace("</p>", "")
}

#[test]
fn the_first_mention_in_a_section_is_linked_and_the_next_section_starts_again() {
    let out = linked(
        "a.md",
        "# T\n\nA cue.\n\nA cue again.\n\n## One\n\nTwo cues.\n\n### Under it\n\nA cue.\n\n## Two\n\nCue.\n",
        None,
    );
    assert!(out.contains("<p>A [cue>cue].</p>"), "{out}");
    assert!(out.contains("<p>A cue again.</p>"), "{out}");
    assert!(out.contains("<p>Two [cues>cue].</p>"), "{out}");
    assert!(out.contains("<p>A cue.</p>"), "a ### is in its ##: {out}");
    assert!(out.contains("<p>[Cue>cue].</p>"), "{out}");
}

#[test]
fn the_longest_term_wins_and_words_are_whole() {
    assert_eq!(
        para("Set the blend\ngamma."),
        "Set the [blend\ngamma>blend gamma]."
    );
    assert_eq!(
        para("A corner-pin warp."),
        "A [corner-pin>corner pin] warp."
    );
    assert_eq!(
        para("The cue-list, cued, rescue."),
        "The cue-list, cued, rescue."
    );
    assert_eq!(para("The cue's fade."), "The [cue>cue]'s fade.");
    assert_eq!(para("cue.toml and x.cue stay"), "cue.toml and x.cue stay");
}

#[test]
fn a_name_needs_its_capitals_and_an_ordinary_word_is_left_to_the_writer() {
    assert_eq!(para("A light bridge, then go."), "A light bridge, then go.");
    assert_eq!(
        para("The Light Bridge."),
        "The [Light Bridge>Light Bridge]."
    );
    assert_eq!(para("A window."), "A window.");
    assert_eq!(
        para("A [window](reference/glossary.md#window)."),
        "A [window>window]."
    );
}

#[test]
fn nothing_is_linked_where_a_link_would_be_in_the_way() {
    let out = linked(
        "a.md",
        "# The cue\n\n`cue` [a cue](b.md)\n\n| cue |\n|---|\n| gamma |\n\n```text\ncue\n```\n",
        None,
    );
    assert!(!out.contains(">cue]"), "{out}");
    assert!(out.contains("<td>[gamma>gamma]</td>"), "{out}");
    // In a step a bold name is the button to press; a longer phrase is a message.
    let steps = linked("a.md", "1. Press **Gamma match** for a cue.\n", None);
    assert!(
        steps.contains("<strong>Gamma match</strong> for a [cue>cue]"),
        "{steps}"
    );
    assert_eq!(
        para("*Gamma match* and *No cue yet*"),
        "<em>[Gamma match>blend gamma]</em> and <em>No cue yet</em>"
    );
}

#[test]
fn a_term_is_not_linked_where_it_is_explained() {
    let text = "# Lamp\n\nThe Light Bridge.\n\n## Light Bridge\n\nThe Light Bridge.\n\n### More\n\nLight Bridge.\n\n## Else\n\nLight Bridge.\n";
    let out = linked("lamp.md", text, None);
    assert_eq!(out.matches("[Light Bridge>").count(), 2, "{out}");
    assert!(out.contains("<p>The Light Bridge.</p>"), "{out}");
    assert_eq!(linked("cues.md", "A cue.\n", None), "<p>A cue.</p>\n");
}

#[test]
fn a_paragraph_gets_one_link_for_25_words_and_names_go_first() {
    assert_eq!(
        para("A cue, the gamma and the Light Bridge."),
        "A cue, the gamma and the [Light Bridge>Light Bridge]."
    );
    let long = format!(
        "A cue, the gamma and the Light Bridge. {}",
        "word ".repeat(42)
    );
    assert!(
        para(&long).starts_with("A [cue>cue], the gamma and the [Light Bridge>Light Bridge]."),
        "{}",
        para(&long)
    );
}

#[test]
fn a_glossary_entry_links_the_other_terms_but_not_its_own() {
    let ids: Vec<String> = [
        "light-bridge",
        "gamma",
        "blend-gamma",
        "cue",
        "go",
        "corner-pin",
        "window",
        "osc",
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    let out = linked(
        "reference/glossary.md",
        "# Glossary\n\n## Words\n\n### cue\n\nA cue comes with GO.\n\nMore: [cue](#cue).\n\n### GO\n\nGO starts a cue.\n",
        Some(&ids),
    );
    assert!(out.contains("<p>A cue comes with [GO>GO].</p>"), "{out}");
    assert!(out.contains("<p>GO starts a [cue>cue].</p>"), "{out}");
}

#[test]
fn mentions_come_in_the_order_of_the_text() {
    let found: Vec<usize> = mentions("OSC and the cue and OSC", &list())
        .into_iter()
        .map(|(_, t)| t)
        .collect();
    assert_eq!(found, [7, 3, 7]);
}

#[test]
fn a_page_uses_a_word_it_names_and_an_ordinary_one_only_by_a_link() {
    let ids: Vec<String> = list().iter().map(|t| t.name.to_lowercase()).collect();
    let page = |text: &str| used(text, &list(), &ids).into_iter().collect::<Vec<_>>();
    assert_eq!(page("# GO\n\nA **cue** and a\nwindow.\n"), [3, 4]);
    assert_eq!(page("The blend\ngamma.\n"), [2]);
    assert_eq!(page("A [hole](../reference/glossary.md#window).\n"), [6]);
    assert_eq!(page("```text\ncue\n```\n\n`GO`\n"), Vec::<usize>::new());
}
