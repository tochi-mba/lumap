use super::*;

fn looks_rule(actual: usize) -> CountRule {
    rule("looks", &["looks", "built-in looks"], actual, &[])
}

#[test]
fn numbers_are_read_in_digits_and_words() {
    assert_eq!(number_value("57"), Some(57));
    assert_eq!(number_value("Seven"), Some(7));
    assert_eq!(number_value("thirty-three"), Some(33));
    assert_eq!(number_value("forty"), Some(40));
    assert_eq!(number_value("thirty-twelve"), None);
    assert_eq!(number_value("looks"), None);
    assert_eq!(number_value(""), None);
}

#[test]
fn words_split_a_number_off_a_hyphenated_noun() {
    assert_eq!(
        words("a 5-tab Phone Remote"),
        ["a", "5", "tab", "phone", "remote"]
    );
    assert_eq!(
        words("thirty-three built-in looks."),
        ["thirty-three", "built-in", "looks"]
    );
}

#[test]
fn a_stale_count_is_reported_with_its_file_and_line() {
    let text = "intro\nlumap has 45 looks and more\n**57 built-in looks**\n";
    let found = stale_counts("README.md", text, &[looks_rule(57)]);
    assert_eq!(found, ["README.md:2: says 45 looks, the code has 57"]);
}

#[test]
fn counts_in_words_with_words_between_and_inside_tags_are_read() {
    let rules = [rule("optical illusions", &["optical illusions"], 7, &[])];
    let text = "seven view-independent optical illusions\n<strong>8</strong> optical illusions";
    let found = stale_counts("site/index.html", text, &rules);
    assert_eq!(
        found,
        ["site/index.html:2: says 8 optical illusions, the code has 7"]
    );
}

#[test]
fn a_rule_with_context_reads_only_lines_that_have_it() {
    let rules = [rule("remote tabs", &["tab", "tabs"], 5, &["remote"])];
    let text = "the inspector has 4 tabs\nthe 4-tab phone remote\n";
    let found = stale_counts("README.md", text, &rules);
    assert_eq!(found, ["README.md:2: says 4 remote tabs, the code has 5"]);
}

#[test]
fn only_fillers_may_sit_between_the_number_and_the_noun() {
    let text = "2 projectors, 3 looks
**4 Show.** Arrange looks
03 Ambient, Looks
";
    let found = stale_counts("x.md", text, &[looks_rule(57)]);
    assert_eq!(found, ["x.md:1: says 3 looks, the code has 57"]);
}

#[test]
fn markdown_toml_blocks_carry_their_heading_and_skip_fragments() {
    let text = "# Top\n## Project file\n\n```toml\nname = \"a\"\n```\n\n<!-- check-docs: fragment -->\n```toml\n[[sources]]\n```\n```text\nx\n```\n";
    let blocks = markdown_toml_blocks(text);
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].heading, "Project file");
    assert_eq!(blocks[0].line, 5);
    assert_eq!(blocks[0].body, "name = \"a\"");
}

#[test]
fn html_toml_blocks_are_found_and_unmarked_projects_reported() {
    let text = "<h3>Minimal &amp; small</h3>\n<pre><code class=\"language-toml\">name = &quot;a&quot;</code></pre>\n<h3>Other</h3>\n<pre><code>schema_version = 2\n[[outputs]]</code></pre>\n<pre><code>lumap looks</code></pre>";
    let (blocks, unmarked) = html_toml_blocks(text);
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].heading, "Minimal & small");
    assert_eq!(blocks[0].body, "name = \"a\"");
    assert_eq!(unmarked.len(), 1, "{unmarked:?}");
    assert!(unmarked[0].contains("\"Other\""), "{unmarked:?}");
}

#[test]
fn html_fragments_are_skipped() {
    let text = "<!-- check-docs: fragment -->\n<pre><code class=\"language-toml\">[[sources]]</code></pre>";
    assert!(html_toml_blocks(text).0.is_empty());
}

#[test]
fn a_broken_snippet_is_reported_with_its_heading() {
    let bad = Block {
            line: 3,
            heading: "Minimal".into(),
            body: "schema_version = 2\n[[surfaces]]\nid = \"s\"\noutput = \"nowhere\"\nsource = \"nothing\"\nwarp = { kind = \"quad\", corners = [{ x = 0.0, y = 0.0 }, { x = 1.0, y = 0.0 }, { x = 1.0, y = 1.0 }, { x = 0.0, y = 1.0 }] }".into(),
        };
    let why = project_problem(&bad).unwrap();
    assert!(why.starts_with("fails validation"), "{why}");
    let unreadable = Block {
        line: 1,
        heading: "x".into(),
        body: "this is not toml = = =".into(),
    };
    assert!(project_problem(&unreadable)
        .unwrap()
        .starts_with("does not read"));
    let problems = snippet_problems(
        "site/docs.html",
        "<h3>Minimal</h3><pre><code class=\"language-toml\">x = = 1</code></pre>",
    );
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].starts_with("site/docs.html:1 (under \"Minimal\")"),
        "{problems:?}"
    );
}

#[test]
fn the_demo_project_is_a_valid_snippet() {
    let text = lumap_core::project::demo_project().to_toml().unwrap();
    let block = Block {
        line: 1,
        heading: "demo".into(),
        body: text,
    };
    assert_eq!(project_problem(&block), None);
}

#[test]
fn enum_variants_and_defaults_are_read_from_source() {
    let src = "pub enum Mode {\n    /// Say.\n    Notify,\n    #[default]\n    Download,\n    Off,\n    Tuple(u8),\n    Named {\n        x: u8,\n    },\n}\n";
    assert_eq!(
        enum_variants(src, "Mode"),
        ["Notify", "Download", "Off", "Tuple", "Named"]
    );
    assert_eq!(default_variant(src, "Mode").as_deref(), Some("Download"));
    assert!(enum_variants(src, "Missing").is_empty());
    assert_eq!(kebab("CropRecording"), "crop-recording");
    assert_eq!(kebab("Looks"), "looks");
}

#[test]
fn command_lists_are_compared_both_ways() {
    let commands = vec![
        "show".to_string(),
        "looks".to_string(),
        "mcp-companion".to_string(),
    ];
    let block = "lumap                     open\nlumap show.lumap.toml     open a project\nlumap show [x]\nlumap looks\nlumap gone --x\nlumap --lab\n";
    assert_eq!(commands_in(block), ["show", "looks", "gone"]);
    let drift = command_drift("README.md", block, &commands);
    assert_eq!(
        drift,
        [
            "README.md: the command list leaves out `lumap mcp-companion`",
            "README.md: the command list shows `lumap gone`, which the CLI does not have",
        ]
    );
}

#[test]
fn labels_and_default_numbers_are_read_from_source() {
    let panel = "match m {\n    Mode::Notify => \"Notify only\",\n    Mode::Download => \"Download automatically\",\n}\nui.selectable_value(&mut m, Mode::Notify, \"x\");\n";
    assert_eq!(
        match_labels(panel, "Mode::"),
        [
            ("Notify".to_string(), "Notify only".to_string()),
            ("Download".to_string(), "Download automatically".to_string()),
        ]
    );
    let settings = "impl Default for PowerSettings {\n    fn default() -> Self {\n        Self {\n            mode: PowerMode::Auto,\n            low_battery_percent: 25,\n        }\n    }\n}\n";
    assert_eq!(
        default_numbers(settings, "impl Default for PowerSettings"),
        [("low_battery_percent".to_string(), 25)]
    );
}

#[test]
fn a_wrong_update_default_is_reported() {
    let labels = vec![
        "Notify only".to_string(),
        "Download automatically".to_string(),
    ];
    let text = "*Notify only* (the default) shows a line\n";
    let found = update_default_drift(
        "docs/manual.md",
        text,
        &labels,
        "Download automatically",
        true,
    );
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].starts_with("docs/manual.md:1:"));
    let good = "*Download automatically* (the default) fetches it\n";
    assert!(update_default_drift("m.md", good, &labels, "Download automatically", true).is_empty());
    assert!(
        update_default_drift("m.md", "nothing", &labels, "Download automatically", false)
            .is_empty()
    );
}

#[test]
fn percent_defaults_belong_to_the_nearest_keyword() {
    let keyed = [("laptop", 25), ("lightbar", 25)];
    let text = "below the laptop threshold (default `25 %`), the lightbar dims (default 35%)\nno keyword (default 10 %)\n";
    let found = percent_default_drift("docs/manual.md", text, &keyed);
    assert_eq!(
        found,
        ["docs/manual.md:1: says the lightbar default is 35 %, the code has 25 %"]
    );
}

#[test]
fn a_stale_count_in_the_platforms_table_is_reported_by_row() {
    let json = r#"{"rows": [
        {"id": "looks", "capability": "Forty-five built-in looks from the Library"},
        {"id": "fine", "capability": "57 looks"},
        {"id": "none", "capability": "Built-in looks and live widgets"}
    ]}"#;
    let found = platform_counts(json, &[looks_rule(57)]).unwrap();
    assert_eq!(
        found,
        ["docs/platforms.json, row `looks`: says 45 looks, the code has 57"]
    );
    assert!(platform_counts("{}", &[looks_rule(57)]).is_err());
    assert!(platform_counts(r#"{"rows": [{"id": "x"}]}"#, &[]).is_err());
}
