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
fn shortcut_keys_are_read_from_the_cheat_sheet() {
    let src = r#"pub const SHORTCUTS: &[(&str, &[(&str, &str)])] = &[
    (
        "Everywhere",
        &[
            ("Ctrl+K", "Command palette"),
            (
                "1–5 / Ctrl+1–5",
                "Workspaces",
            ),
        ],
    ),
    (
        "Design",
        &[("Arrows / Tab", "Nudge (Shift ×10)")],
    ),
];
"#;
    assert_eq!(
        shortcut_keys(src),
        ["Ctrl+K", "1-5 / Ctrl+1-5", "Arrows / Tab"]
    );
    assert!(shortcut_keys("nothing").is_empty());
}

#[test]
fn keyboard_tables_are_compared_both_ways() {
    let md = "# M\n## 10. Keyboard\n\n| Key | Action |\n|---|---|\n| `Ctrl+K` | Palette |\n| `1-5` / `Ctrl+1-5` | Workspaces |\n| `Q` | Gone |\n\n## 11. Next\n| `Z` | not read |\n";
    let cells = key_cells(md, "## 10. Keyboard", false);
    assert_eq!(
        cells,
        [
            (6, "Ctrl+K".to_string()),
            (7, "1-5 / Ctrl+1-5".to_string()),
            (8, "Q".to_string()),
        ]
    );
    let keys = vec![
        "Ctrl+K".to_string(),
        "1-5 / Ctrl+1-5".to_string(),
        "Arrows / Tab".to_string(),
    ];
    assert_eq!(
        shortcut_drift("docs/manual.md", &cells, &keys),
        [
            "docs/manual.md: the keyboard table leaves out `Arrows / Tab` (SHORTCUTS in panels/widgets.rs)",
            "docs/manual.md:8: the keyboard table lists `Q`, which the app's SHORTCUTS do not have",
        ]
    );
    let html = "<h3>Keyboard Shortcuts</h3>\n<table>\n<tr><th colspan=\"2\">Rig</th></tr>\n<tr><td><kbd>Ctrl+K</kbd></td><td>x</td></tr>\n</table>\n<tr><td>after</td></tr>";
    assert_eq!(
        key_cells(html, "<h3>Keyboard Shortcuts</h3>", true),
        [(4, "Ctrl+K".to_string())]
    );
    assert!(key_cells("no heading", "## 10. Keyboard", false).is_empty());
}

#[test]
fn run_in_headings_row_headings_placeholders_and_code_are_not_labels() {
    let strings = Strings::new([
        r#""Remote network" format!("Fetching the weather for {}...", p) "AI Companion""#,
    ]);
    let text = "**Which network.** *Remote network* picks it.\n- **A watchdog.** restarts it.\n*Fetching the weather for <place>...*\n- **AI Companion (`v1`).** plugs in\nOpen **Interactive -> Remote network**\n";
    let found = missing_labels("docs/manual.md", text, &strings);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("docs/manual.md:5: names \"Interactive\""),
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
