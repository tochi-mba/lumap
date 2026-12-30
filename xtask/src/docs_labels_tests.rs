use super::*;

#[test]
fn string_literals_skip_comments_and_read_escapes() {
    let src = r#"
// "not this"
/* nor "this" */
let a = "Open {out} window";
let b = r"Raw \n";
let c = '"';
let d = "Fetches the weather \
         every half hour \"now\"";
fn f<'a>(x: &'a str) -> &'a str { "Life" }
let e = "\u{2026}";
"#;
    assert_eq!(
        string_literals(src),
        [
            "Open {out} window",
            "Raw \\n",
            "Fetches the weather every half hour \"now\"",
            "Life",
            "\u{2026}",
        ]
    );
}

#[test]
fn markdown_emphasis_is_found_outside_code() {
    let text = "Click **Go live** or *Save as…* (`*not* this`).\n```\n*nor this*\n```\n* a bullet with *Undo*\n2 * 3 * 4\n";
    let found: Vec<(usize, String)> = markdown_emphasis(text)
        .into_iter()
        .map(|e| (e.line, e.text))
        .collect();
    assert_eq!(
        found,
        [
            (1, "Go live".to_string()),
            (1, "Save as…".to_string()),
            (5, "Undo".to_string()),
        ]
    );
}

#[test]
fn html_emphasis_strips_tags_and_skips_code() {
    let text =
        "<p><em>Room &amp; sound</em>\n<strong>GO</strong> <strong><code>x</code></strong></p>";
    let found: Vec<(usize, String)> = html_emphasis(text)
        .into_iter()
        .map(|e| (e.line, e.text))
        .collect();
    assert_eq!(
        found,
        [(1, "Room & sound".to_string()), (2, "GO".to_string())]
    );
}

#[test]
fn labels_are_capitalised_short_phrases_without_code() {
    assert!(looks_like_label("Go live"));
    assert!(!looks_like_label("not a label"));
    assert!(!looks_like_label("Uses `x`"));
    assert!(!looks_like_label("Triggers:"));
    assert!(!looks_like_label(&"A".repeat(70)));
}

#[test]
fn strings_match_plain_templated_and_shortened_labels() {
    let strings = Strings::new([
        r#"ui.button("Go live"); format!("Open {out} window"); format!("Now playing, {}", s);
           "Scan this projector in Setup first, so lumap knows where the ledges are.";
           format!("{}", x); "Save as…""#,
    ]);
    assert!(strings.has("Go live"));
    assert!(strings.has("go LIVE"));
    assert!(strings.has("Open P1 window"));
    assert!(strings.has("Now playing, atelier"));
    assert!(strings.has("Scan this projector in Setup first, ..."));
    assert!(strings.has("Save as..."));
    assert!(
        strings.has("Now playing, atelier and more"),
        "the rest is the placeholder"
    );
    let update = Strings::new([r#"format!("Download of lumap {v} failed ({why}); try again.")"#]);
    assert!(update.has("Download of lumap 0.14.0 failed"));
    assert!(!update.has("Download of lumap 0.14.0 worked"));
    assert!(!strings.has("Projector check"));
    assert!(
        !strings.has("Anything at all"),
        "a bare placeholder matches nothing"
    );
}

#[test]
fn a_renamed_button_is_reported_with_file_and_line() {
    let strings = Strings::new([r#""Go live" "Settings…" "Updates""#]);
    let text = "Press **Go live**.\nOpen *Menu > Settings… > Updates*.\nThen *Projector check*.\n";
    let found = missing_labels("docs/manual.md", text, &strings);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].starts_with("docs/manual.md:2: names \"Menu\""),
        "{found:?}"
    );
    assert!(
        found[1].starts_with("docs/manual.md:3: names \"Projector check\""),
        "{found:?}"
    );
    let html = "<p><strong>Go live</strong> then <em>Optical Beacon Scan</em></p>";
    let found = missing_labels("site/docs.html", html, &strings);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("Optical Beacon Scan"));
}

#[test]
fn run_in_headings_row_headings_placeholders_and_code_are_not_labels() {
    let strings = Strings::new([
        r#""Remote network" format!("Fetching the weather for {}...", p) "AI Companion""#,
    ]);
    let text = "**Which network.** *Remote network* picks it.\n- **A watchdog.** restarts it.\n*Fetching the weather for <place>...*\n*Fetching the weather for \\<place>...*\n- **AI Companion (`v1`).** plugs in\nOpen **Interactive -> Remote network**\n";
    let found = missing_labels("docs/manual.md", text, &strings);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("docs/manual.md:6: names \"Interactive\""),
        "{found:?}"
    );
    let html = "<tr><td><strong>OSC (UDP 9000)</strong></td><td><em>Remote network</em></td></tr>";
    assert!(missing_labels("site/docs.html", html, &strings).is_empty());
    assert_eq!(
        blank_parens("AI Companion (    ) card (x)"),
        "AI Companion card (x)"
    );
    assert_eq!(placeholders_to_dots("Add <name> now"), "Add ... now");
}

#[test]
fn page_text_is_searched_whole() {
    let mut strings = Strings::default();
    strings.add_text("<button>Hold to talk</button>");
    assert!(strings.has("Hold to talk"));
}

#[test]
fn a_few_letters_of_a_literal_do_not_vouch_for_another_name() {
    let strings = Strings::new([
        r#"format!("{n} solids"); format!("Show {id}"); format!("{} guide", ws); "Design";
           format!("Next: {} · {}", n, title); format!("Until {}", part); "Evening"; "Pinned here""#,
    ]);
    assert!(!strings.has("Patterns & Solids"));
    assert!(!strings.has("Show on wall"));
    assert!(!strings.has("Pin"), "a part of a word is no name");
    // The value is itself a string of the app, or the fixed pieces are all there.
    assert!(strings.has("Design guide"));
    assert!(strings.has("Until Evening"));
    assert!(strings.has("Next: 3 · Finale"));
    // Two short words are in too many names to vouch for a long one.
    let strings =
        Strings::new([r#"format!("The {} on {}", a, b); format!("On the wall: {what}.")"#]);
    assert!(!strings.has("The calibration wizard for corners"));
    assert!(strings.has("On the wall: Grid, on projector left"));
}

#[test]
fn a_name_over_the_end_of_a_line_is_read_whole() {
    let text = "Press **Reset\n  center** and pick *Soft\n  brush* or *Crisp pen* style.\n\n\
                - **A run-in\n  heading.** Text\n- 2 * 3\n- *Next item*\n";
    let found = markdown_emphasis(text);
    let said: Vec<_> = found
        .iter()
        .map(|e| (e.line, e.text.as_str(), e.lead))
        .collect();
    assert_eq!(
        said,
        [
            (1, "Reset center", false),
            (2, "Soft brush", false),
            (3, "Crisp pen", false),
            (5, "A run-in heading.", true),
            (8, "Next item", false),
        ]
    );
}

#[test]
fn what_only_a_test_says_is_on_no_screen() {
    let code = "#[cfg(test)]\nmod song_tests;\nui.button(\"Go live\");\n\
                #[cfg(test)]\n#[allow(clippy::unwrap_used)]\nmod tests {\n    \"Old name\"\n}\n\
                #[cfg(test)]\nfn drag(\n    at: f32,\n) {\n    \"Old handle\"\n}\n\
                impl Thing {\n    #[cfg(test)]\n    fn test_only() {\n        \"Hidden helper\"\n    }\n    fn live() {\n        \"Blackout\"\n    }\n}\n";
    let strings = Strings::new([without_tests(code).as_str()]);
    assert!(strings.has("Go live") && strings.has("Blackout"));
    assert!(
        !strings.has("Old name") && !strings.has("Old handle") && !strings.has("Hidden helper")
    );
    for name in ["tests", "song_tests.rs", "tests_v2.rs", "spot_test.rs"] {
        assert!(is_for_tests(name), "{name}");
    }
    for name in ["test_shot.rs", "latest.rs", "steps"] {
        assert!(!is_for_tests(name), "{name}");
    }
}

#[test]
fn an_ordinary_name_the_app_no_longer_has_is_refused() {
    let strings = Strings::new([r#""Go live" "+ Add show…""#]);
    let list = "# says what it does\nGo live\nStore this look\n+ Add show...\nKlakSpout\n\
                # opens a paragraph of a guide\nA second camera\nAn old heading\n";
    let run_in =
        run_in_headings("- **A second camera.** It can watch.\nPress **An old heading**.\n");
    let found = stale_ordinary("docs/ordinary-names.txt", list, &strings, &run_in);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].starts_with(
            "docs/ordinary-names.txt:3: \"Store this look\" is in no string in crates/"
        ),
        "{found:?}"
    );
    assert!(
        found[1].starts_with("docs/ordinary-names.txt:8: \"An old heading\" opens no paragraph"),
        "{found:?}"
    );
}
