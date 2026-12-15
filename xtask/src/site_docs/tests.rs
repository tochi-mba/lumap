use super::markdown::{headings, is_key, render, slug, Picture, Resolve};
use super::*;

/// Keeps links as they are and calls every picture 4 by 3.
pub struct Plain;

impl Resolve for Plain {
    fn link(&mut self, href: &str) -> Result<String, String> {
        if href == "gone.md" {
            return Err("gone.md does not exist".into());
        }
        Ok(href.into())
    }
    fn picture(&mut self, src: &str) -> Result<Picture, String> {
        Ok(Picture {
            src: src.into(),
            size: (4, 3),
        })
    }
    fn entry(&self, href: &str, _words: &str) -> Option<String> {
        href.strip_prefix("reference/glossary.md#")
            .map(str::to_string)
    }
}

fn html(text: &str) -> String {
    let body = render(text, &headings(text), &[], &mut Plain);
    assert_eq!(body.problems, vec![]);
    body.html
}

#[test]
fn heading_ids_are_githubs_and_unique() {
    assert_eq!(slug("8. The camera"), "8-the-camera");
    assert_eq!(
        slug("\"Starting the camera\" never ends"),
        "starting-the-camera-never-ends"
    );
    assert_eq!(slug("Power & battery"), "power--battery");
    assert_eq!(slug("`.lumap.toml`"), "lumaptoml");
    let ids: Vec<String> = headings("# A\n## Same\n## Same\n## Same-1\n## Same\n")
        .into_iter()
        .map(|h| h.id)
        .collect();
    assert_eq!(ids, ["a", "same", "same-1", "same-1-1", "same-2"]);
}

#[test]
fn headings_carry_a_link_and_the_studio_tag() {
    let out = html("# Title\n\n## Edge `blending` (Studio only)\n");
    assert!(out.starts_with("<h1 id=\"title\">Title</h1>\n"), "{out}");
    assert!(out.contains("<h2 id=\"edge-blending-studio-only\">Edge <code>blending</code> <span class=\"studio-tag\">Studio only</span> <a class=\"heading-link\" href=\"#edge-blending-studio-only\" aria-label=\"Link to: Edge blending\">"), "{out}");
}

#[test]
fn code_gets_a_copy_button_and_text_is_escaped() {
    let out = html("```text\nlumap <a> \"b\"\nnext\n```\n\na & b `<id>`\n");
    assert!(
        out.contains("data-copy=\"lumap &lt;a&gt; &quot;b&quot;&#10;next\">Copy</button>"),
        "{out}"
    );
    assert!(
        out.contains("<code class=\"language-text\">lumap &lt;a&gt; &quot;b&quot;\nnext</code>"),
        "{out}"
    );
    assert!(out.contains("a &amp; b <code>&lt;id&gt;</code>"), "{out}");
}

#[test]
fn tables_sit_in_a_box_that_scrolls() {
    let out = html("## Keys\n\n| A | B |\n|---|---|\n| 1 | 2 |\n");
    assert!(
        out.contains("<div class=\"table-wrap\" tabindex=\"0\" role=\"group\" aria-label=\"Table: Keys\"><table class=\"api-table\">"),
        "{out}"
    );
    assert!(out.contains("<th scope=\"col\">A</th>"), "{out}");
    assert!(
        out.contains("<td>2</td></tr>\n</tbody></table></div>"),
        "{out}"
    );
}

#[test]
fn callouts_come_from_a_paragraph_or_a_quote() {
    let one = html("**Warning:** hot.\n");
    assert_eq!(
        one,
        "<div class=\"callout callout-warning\" role=\"note\"><p><strong>Warning:</strong> hot.</p>\n</div>\n"
    );
    let two = html("> **Tip:** press it.\n>\n> Twice.\n");
    assert_eq!(
        two,
        "<div class=\"callout callout-tip\" role=\"note\">\n<p><strong>Tip:</strong> press it.</p>\n<p>Twice.</p>\n</div>\n"
    );
    assert!(html("> said\n").starts_with("<blockquote>"));
    assert!(html("**Bold:** text\n").starts_with("<p><strong>"));
}

#[test]
fn keys_are_told_from_code() {
    for key in [
        "Ctrl+K",
        "Space",
        "F10",
        "Alt+[",
        "1-5",
        "Ctrl+1-5",
        "B",
        "?",
        "Ctrl+Shift+Z",
        "Ctrl+0",
        "Escape",
    ] {
        assert!(is_key(key), "{key}");
    }
    for code in [
        "0", "15", "/cue/go", "F99", "lumap", "a+b", "", "Foo+K", "x",
    ] {
        assert!(!is_key(code), "{code}");
    }
    assert!(html("`Ctrl+K`\n").contains("<kbd>Ctrl+K</kbd>"));
}

#[test]
fn only_folds_and_small_marks_pass_as_html() {
    let out = html("<details>\n<summary>How it works</summary>\n\nText.\n\n</details>\n");
    assert!(
        out.contains("<details>\n<summary>How it works</summary>") && out.contains("</details>"),
        "{out}"
    );
    assert!(!html("<!-- check-docs: fragment -->\n\nText\n").contains("check-docs"));
    let text = "One\n\nthe <id> of it\n\n[x](gone.md)\n\n<details>\n\nopen\n\n![](a.png)\n";
    let body = render(text, &[], &[], &mut Plain);
    let lines: Vec<usize> = body.problems.iter().map(|(l, _)| *l).collect();
    assert_eq!(lines, [3, 5, 11, 1], "{:?}", body.problems);
}

#[test]
fn pictures_say_their_size() {
    assert!(html("![A wall](a.png)\n")
        .contains("<img src=\"a.png\" alt=\"A wall\" width=\"4\" height=\"3\" loading=\"lazy\">"));
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend([0, 0, 2, 0x80, 0, 0, 1, 0x68]);
    assert_eq!(picture::size(&png), Some((640, 360)));
    assert_eq!(picture::size(b"GIF89a\x40\x01\xf0\0"), Some((320, 240)));
    let jpeg = [
        0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 1, 0xff, 0xc0, 0, 11, 8, 0, 240, 1, 64,
    ];
    assert_eq!(picture::size(&jpeg), Some((320, 240)));
    let webp = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0\x3f\x01\0\xef\0\0";
    assert_eq!(picture::size(webp), Some((320, 240)));
    assert_eq!(picture::size(b"hello"), None);
    assert_eq!(picture::size(&[0xff, 0xd8, 0xff]), None);
}

#[test]
fn addresses_are_relative_to_the_page() {
    assert_eq!(
        relative("docs/rig/scan.html", "docs/rig/camera.html"),
        "camera.html"
    );
    assert_eq!(
        relative("docs/rig/scan.html", "docs/design/looks.html"),
        "../design/looks.html"
    );
    assert_eq!(
        relative("docs/rig/scan.html", "styles.css"),
        "../../styles.css"
    );
    assert_eq!(relative("docs.html", "docs/a.html"), "docs/a.html");
    assert_eq!(
        join("docs/rig/a.md", "../../xtask/b.rs").as_deref(),
        Some("xtask/b.rs")
    );
    assert_eq!(join("docs/a.md", "../../b"), None);
}

#[test]
fn front_matter_is_read_and_keeps_line_numbers() {
    let (front, text) =
        front_matter("---\nupdated: 2026-12-15\nrelated: [a.md, ../b/c.md]\n---\n# T\n").unwrap();
    assert_eq!(front.updated.as_deref(), Some("2026-12-15"));
    assert_eq!(front.related, ["a.md", "../b/c.md"]);
    assert_eq!(text, "\n\n\n\n# T\n");
    assert!(front_matter("---\nupdated: today\n---\n").is_err());
    assert!(front_matter("---\ncolour: red\n---\n").is_err());
    assert!(front_matter("---\nupdated: 2026-12-15\n").is_err());
    assert_eq!(shell::long_date("2026-12-05"), "5 December 2026");
}

/// A repository with two pages, in a folder of its own.
struct Repo(std::path::PathBuf);

impl Repo {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("xtask-docs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let repo = Self(root);
        repo.write("site/index.html", "<p>v1.2.0</p>\n");
        repo.write("Cargo.toml", "[workspace.package]\nversion = \"1.2.0\"\n");
        repo.write("docs/notes.md", "# Notes\n");
        repo.write("docs/old.md", "# Old\n");
        repo.write(
            "docs/nav.json",
            r#"{"about": "test", "sections": [{"title": "Rig", "description": "The wall.", "anchor": "rig", "pages": [
                {"file": "rig/a.md", "title": "A", "description": "Everything about the letter A."},
                {"file": "rig/b.md", "title": "B", "description": "Everything about the letter B.", "anchor": "bee"},
                {"file": "reference/whats-new/1-2.md", "title": "New", "description": "What changed in 1.2."},
                {"file": "reference/glossary.md", "title": "Glossary", "description": "What each word means here."}]}],
              "left_out": [{"file": "notes.md", "why": "for writers"}], "moved": ["old.md"]}"#,
        );
        repo.write(
            "docs/rig/a.md",
            "---\nupdated: 2026-12-15\nrelated: [b.md]\n---\n# A\n\n[b](b.md#two) [me](#a) [code](../../site)\n\nThe Big B is next, or [that one](../reference/glossary.md#big-b), or [Big B](b.md).\n\n## More\n\nA Big B.\n",
        );
        repo.write(
            "docs/rig/b.md",
            "---\nupdated: 2026-12-15\n---\n# B\n\n## Two\n\n## Three \u{2192}\n\ntext\n",
        );
        repo.write(
            "docs/reference/glossary.md",
            "---\nupdated: 2026-12-15\n---\n# Glossary\n",
        );
        repo.write(
            "docs/terms.json",
            r#"[{"name": "Big B", "also": [], "how": "N", "goes_to": "rig/b.md#two", "group": "Letters", "says": "The second letter, big."}]"#,
        );
        repo.write(
            "docs/reference/whats-new/1-2.md",
            "---\nupdated: 2026-12-15\n---\n# New\n\ntext\n",
        );
        repo
    }

    fn write(&self, path: &str, text: &str) {
        let to = self.0.join(path);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, text).unwrap();
    }

    fn problems(&self) -> String {
        build(&self.0).unwrap().problems.join("\n")
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_small_site_is_made_once_and_then_stays_current() {
    let repo = Repo::new("good");
    assert_eq!(repo.problems(), "");
    assert!(run(&repo.0, false).is_err(), "nothing written yet");
    run(&repo.0, true).unwrap();
    run(&repo.0, false).unwrap();
    let a = std::fs::read_to_string(repo.0.join("site/docs/rig/a.html")).unwrap();
    for want in [
        "<a href=\"b.html#two\">b</a>",
        "<a href=\"#a\">me</a>",
        "<a href=\"https://github.com/tochi-mba/lumap/tree/main/site\">code</a>",
        "<a href=\"b.html\" >",
        "href=\"../../styles.css\"",
        "aria-current=\"page\">A</a>",
        "<a class=\"next\" rel=\"next\" href=\"b.html\"><span>Next</span>B</a>",
        "Last updated <time datetime=\"2026-12-15\">15 December 2026</time>",
        "edit/main/docs/rig/a.md\">Edit this page",
    ] {
        let want = want.replace("\" >", "\">");
        assert!(a.contains(&want), "{want}\n{a}");
    }
    // The list gives the page a link, and the box over a word its text.
    let terms = std::fs::read_to_string(repo.0.join("site/terms.json")).unwrap();
    assert_eq!(
        terms,
        "{\n\"big-b\":[\"Big B\",\"The second letter, big.\"]\n}\n"
    );
    assert!(
        a.contains("<p>A <a class=\"term\" data-term=\"big-b\" href=\"b.html#two\">Big B</a>.</p>"),
        "{a}"
    );
    assert!(
        a.contains(
            "<p>The Big B is next, or <a class=\"term\" data-term=\"big-b\" href=\"../reference/glossary.html#big-b\">that one</a>, or <a class=\"term\" data-term=\"big-b\" href=\"b.html\">Big B</a>.</p>"
        ),
        "{a}"
    );
    let b = std::fs::read_to_string(repo.0.join("site/docs/rig/b.html")).unwrap();
    assert!(
        b.contains("<a href=\"#two\">Two</a>") && b.contains("Three \u{2192}"),
        "{b}"
    );
    let front = std::fs::read_to_string(repo.0.join("site/docs.html")).unwrap();
    assert!(
        front.contains("id=\"rig\"") && front.contains("<li id=\"bee\">"),
        "{front}"
    );
    let map = std::fs::read_to_string(repo.0.join("site/sitemap.xml")).unwrap();
    assert!(map.contains("lumap/docs/rig/b.html</loc>"), "{map}");

    let list = std::fs::read_to_string(repo.0.join("site/docs/search.json")).unwrap();
    assert!(
        list.contains(
            "{\"section\":\"Rig\",\"title\":\"B\",\"url\":\"rig/b.html\",\"parts\":[[\"\",\"\","
        ) && list.contains("[\"Two\",\"two\","),
        "{list}"
    );
    // The search knows the word, and not the pages that use it.
    assert!(
        list.starts_with(
            "{\"terms\":[\n[\"Big B\",[],\"The second letter, big.\",\"rig/b.html#two\"]\n],"
        ) && !list.contains("Used on"),
        "{list}"
    );
    let words = std::fs::read_to_string(repo.0.join("site/docs/reference/glossary.html")).unwrap();
    assert!(words.contains("<p class=\"used-on\">Used on: "), "{words}");
    assert!(a.contains("data-index=\"../search.json\""), "{a}");

    // Windows line endings are the same page; a changed or left-over one is not.
    repo.write("site/docs/rig/a.html", &a.replace('\n', "\r\n"));
    run(&repo.0, false).unwrap();
    repo.write("site/docs/gone.html", "");
    let why = run(&repo.0, false).unwrap_err().to_string();
    assert!(why.contains("docs/gone.html"), "{why}");
    run(&repo.0, true).unwrap();
    assert!(!repo.0.join("site/docs/gone.html").exists());
    repo.write(
        "docs/rig/b.md",
        "---\nupdated: 2026-12-15\n---\n# B\n\n## Two\n",
    );
    let why = run(&repo.0, false).unwrap_err().to_string();
    assert!(
        why.contains("docs/rig/b.html") && why.contains("cargo xtask docs"),
        "{why}"
    );
}

#[test]
fn what_is_wrong_with_a_page_is_named_with_its_file_and_line() {
    let repo = Repo::new("bad");
    repo.write(
        "docs/rig/a.md",
        "---\nupdated: 2026-12-15\nrelated: [c.md]\n---\n# Other\n\n#### Deep\n\n[x](b.md#nope)\n[y](../old.md)\n[z](gone.md)\n",
    );
    repo.write("docs/stray.md", "# Stray\n");
    std::fs::remove_file(repo.0.join("docs/rig/b.md")).unwrap();
    let why = repo.problems();
    for want in [
        "docs/stray.md is not in docs/nav.json",
        "docs/nav.json: docs/rig/b.md does not exist",
        "docs/rig/a.md: the title is \"Other\" and docs/nav.json says \"A\"",
        "docs/rig/a.md: \"Deep\" skips a heading level",
        "docs/rig/a.md:9: docs/rig/b.md has no heading #nope",
        "docs/rig/a.md:10: docs/old.md only says where its text went",
        "docs/rig/a.md:11: the link gone.md goes to docs/rig/gone.md",
        "docs/rig/a.md:1: related: c.md is not a page",
    ] {
        assert!(why.contains(want), "{want}\n{why}");
    }
    assert!(run(&repo.0, true).is_err());
    assert!(
        !repo.0.join("site/docs").exists(),
        "nothing is written from a broken page"
    );
}

#[test]
fn a_new_version_is_not_released_with_the_old_one_on_the_site() {
    let repo = Repo::new("version");
    run(&repo.0, true).unwrap();
    let page = std::fs::read_to_string(repo.0.join("site/docs/rig/a.html")).unwrap();
    assert!(
        page.contains("These docs describe lumap 1.2.0")
            && page.contains(
                "issues/new?labels=docs&amp;title=Docs%3A%20A&amp;body=Page%3A%20https%3A%2F%2F"
            ),
        "{page}"
    );
    let front = std::fs::read_to_string(repo.0.join("site/docs.html")).unwrap();
    assert!(
        front.contains(
            "lumap 1.2.0, the newest release: <a href=\"docs/reference/whats-new/1-2.html\">"
        ),
        "{front}"
    );
    repo.write("Cargo.toml", "[workspace.package]\nversion = \"1.2.1\"\n");
    assert_eq!(
        repo.problems(),
        "site/index.html:1: says v1.2.0, and Cargo.toml says 1.2.1"
    );
    repo.write("site/index.html", "<p>v1.2.1.</p>");
    let why = run(&repo.0, false).unwrap_err().to_string();
    assert!(
        why.contains("docs/rig/a.html") && why.contains("docs.html"),
        "{why}"
    );
    repo.write("Cargo.toml", "[workspace.package]\nversion = \"1.3.0\"\n");
    repo.write("site/index.html", "");
    assert!(
        repo.problems()
            .starts_with("docs/reference/whats-new/1-3.md is not in docs/nav.json"),
        "{}",
        repo.problems()
    );
}

#[test]
fn the_glossary_is_made_and_a_change_to_it_by_hand_is_noticed() {
    let repo = Repo::new("glossary");
    run(&repo.0, true).unwrap();
    let path = repo.0.join("docs/reference/glossary.md");
    let page = std::fs::read_to_string(&path).unwrap();
    assert!(
        page.ends_with(
            "## Letters\n\n### Big B\n\nThe second letter, big.\n\nMore about it: [B](../rig/b.md#two).\n\nUsed on: [A](../rig/a.md).\n"
        ),
        "{page}"
    );
    run(&repo.0, false).unwrap();
    repo.write("docs/reference/glossary.md", &(page + "\nMore.\n"));
    let why = run(&repo.0, false).unwrap_err().to_string();
    assert!(why.contains("docs/terms.json"), "{why}");
    run(&repo.0, true).unwrap();
    run(&repo.0, false).unwrap();
}

#[test]
fn every_page_says_when_it_last_changed() {
    let repo = Repo::new("undated");
    repo.write("docs/rig/b.md", "# B\n\n## Two\n");
    let why = repo.problems();
    assert!(
        why.contains("docs/rig/b.md: the front matter has no `updated:"),
        "{why}"
    );
    let page = {
        repo.write(
            "docs/rig/b.md",
            "---\nupdated: 2026-12-15\n---\n# B\n\n## Two\n",
        );
        run(&repo.0, true).unwrap();
        std::fs::read_to_string(repo.0.join("site/docs/rig/b.html")).unwrap()
    };
    assert!(page.contains("src=\"../../docs.js\""), "{page}");
}

#[test]
fn the_committed_site_is_current() {
    run(&crate::root(), false).unwrap();
}
