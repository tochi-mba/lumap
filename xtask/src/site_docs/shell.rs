//! What is round the text of every docs page: the header, the tree, the page's own contents,
//! where you are, what comes next, and the foot. And the docs' front page, `site/docs.html`.

use super::markdown::{escape, Heading};
use super::nav::{Entry, Nav, Section};
use super::{relative, version, ADDRESS, REPOSITORY};
use std::fmt::Write as _;

/// One page, ready to be put in its shell.
pub struct Page<'a> {
    /// The section it is in.
    pub section: &'a Section,
    /// Its line of the manifest.
    pub entry: &'a Entry,
    /// Its headings.
    pub headings: &'a [Heading],
    /// Its HTML, starting with the `h1`.
    pub body: &'a str,
    /// The day it last changed.
    pub updated: Option<&'a str>,
    /// Pages to offer under it.
    pub related: &'a [&'a Entry],
    /// The lumap it describes.
    pub version: &'a str,
}

/// The whole HTML of a docs page.
pub fn page(nav: &Nav, page: &Page<'_>) -> String {
    let path = page.entry.html();
    let mut main = String::from("    <div class=\"docs-layout\">\n");
    main.push_str(&tree(nav, &path));
    main.push_str(&contents(page.headings));
    main.push_str("      <article class=\"docs-page\">\n");
    let _ = writeln!(
        main,
        "        <nav class=\"breadcrumbs\" aria-label=\"Where you are\"><ol><li><a href=\"{home}\">Docs</a></li><li><a href=\"{home}#{anchor}\">{section}</a></li><li aria-current=\"page\">{title}</li></ol></nav>",
        home = relative(&path, "docs.html"),
        anchor = page.section.anchor,
        section = escape(&page.section.title),
        title = escape(&page.entry.title),
    );
    main.push_str(page.body);
    main.push_str(&foot(nav, page, &path));
    main.push_str("      </article>\n    </div>\n");
    document(
        &path,
        &format!("{} - lumap docs - REX Technologies", page.entry.title),
        &page.entry.description,
        &main,
    )
}

/// The docs' front page: a card for each section, with its pages.
pub fn front(nav: &Nav, version: &str) -> String {
    let path = "docs.html";
    let mut main = String::from(
        r#"    <section class="docs-hero" id="top">
      <p class="eyebrow signal">lumap docs</p>
      <h1>Documentation</h1>
      <p class="hero-lede">How to put a picture on a wall with one or more projectors, and what to do next. New here? Start at the top. Stuck? Go to Troubleshooting under Reference.</p>
"#,
    );
    main.push_str(&search_box(path));
    let _ = writeln!(
        main,
        "      <p class=\"docs-version\">These docs describe lumap {version}: <a href=\"docs/{}.html\">what's new in it</a>. An older lumap has the docs for its own version in the docs folder beside it.</p>",
        version::whats_new(version).trim_end_matches(".md"),
    );
    main.push_str("    </section>\n    <div class=\"docs-cards\">\n");
    for section in &nav.sections {
        let _ = writeln!(
            main,
            "      <section class=\"docs-card\" id=\"{}\">\n        <h2>{}</h2>\n        <p>{}</p>\n        <ul>",
            section.anchor,
            escape(&section.title),
            escape(&section.description)
        );
        for p in &section.pages {
            let id = p
                .anchor
                .as_deref()
                .map(|a| format!(" id=\"{a}\""))
                .unwrap_or_default();
            let _ = writeln!(
                main,
                "          <li{id}><a href=\"{}\">{}</a><span>{}</span></li>",
                p.html(),
                escape(&p.title),
                escape(&p.description)
            );
        }
        main.push_str("        </ul>\n      </section>\n");
    }
    main.push_str("    </div>\n");
    document(
        path,
        "Documentation - lumap - REX Technologies",
        "The lumap documentation: set up projectors, scan the room, put looks on the wall, run a show, leave a room on, and build on lumap.",
        &main,
    )
}

/// The tree on the left: every section, the one you are in open.
fn tree(nav: &Nav, path: &str) -> String {
    let mut out = String::from(
        r#"      <div class="docs-sidebar">
"#,
    );
    out.push_str(&search_box(path));
    out.push_str(
        r#"        <button class="docs-toc-toggle" type="button" aria-expanded="false" aria-controls="docs-toc">Browse topics</button>
        <nav id="docs-toc" class="docs-toc" aria-label="Docs pages">
"#,
    );
    for section in &nav.sections {
        let open = section.pages.iter().any(|p| p.html() == path);
        let _ = writeln!(
            out,
            "          <details{}><summary>{}</summary><ul>",
            if open { " open" } else { "" },
            escape(&section.title)
        );
        for p in &section.pages {
            let html = p.html();
            let current = if html == path {
                " aria-current=\"page\""
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "            <li><a href=\"{}\"{current}>{}</a></li>",
                relative(path, &html),
                escape(&p.title)
            );
        }
        out.push_str("          </ul></details>\n");
    }
    out.push_str("        </nav>\n      </div>\n");
    out
}

/// The search box and its results. Hidden without scripts: the tree is there to be read.
fn search_box(path: &str) -> String {
    format!(
        r#"        <div class="docs-find" role="search">
          <label for="docs-search">Search the docs <kbd aria-hidden="true">/</kbd></label>
          <input id="docs-search" type="search" role="combobox" aria-expanded="false" aria-controls="docs-results" aria-autocomplete="list" autocomplete="off" spellcheck="false" placeholder="Type a word, such as MIDI" data-index="{index}">
          <ul id="docs-results" role="listbox" aria-label="Search results" hidden></ul>
          <p id="docs-search-status" aria-live="polite"></p>
          <p id="docs-search-none" hidden>Try another word, look it up in the <a href="{glossary}">glossary</a>, or see <a href="{trouble}">Troubleshooting</a>.</p>
        </div>
"#,
        index = relative(path, "docs/search.json"),
        glossary = relative(path, "docs/reference/glossary.html"),
        trouble = relative(path, "docs/reference/troubleshooting.html"),
    )
}

/// "On this page": the `##` and `###` headings. Nothing for a page with fewer than two.
fn contents(headings: &[Heading]) -> String {
    let shown: Vec<&Heading> = headings
        .iter()
        .filter(|h| h.level == 2 || h.level == 3)
        .collect();
    if shown.len() < 2 {
        return String::new();
    }
    let mut out = String::from(
        r#"      <nav class="page-toc" aria-label="On this page">
        <button class="page-toc-toggle" type="button" aria-expanded="false" aria-controls="page-toc">On this page</button>
        <p class="page-toc-title" aria-hidden="true">On this page</p>
        <ul id="page-toc">
"#,
    );
    for h in shown {
        let _ = writeln!(
            out,
            "          <li class=\"level-{}\"><a href=\"#{}\">{}</a></li>",
            h.level,
            h.id,
            escape(&h.text)
        );
    }
    out.push_str("        </ul>\n      </nav>\n");
    out
}

fn foot(nav: &Nav, page: &Page<'_>, path: &str) -> String {
    let mut out = String::from("        <footer class=\"docs-foot\">\n");
    if !page.related.is_empty() {
        out.push_str("          <h2 id=\"related-pages\">Related</h2>\n          <ul>\n");
        for p in page.related {
            let _ = writeln!(
                out,
                "            <li><a href=\"{}\">{}</a><span>{}</span></li>",
                relative(path, &p.html()),
                escape(&p.title),
                escape(&p.description)
            );
        }
        out.push_str("          </ul>\n");
    }
    let order: Vec<&Entry> = nav.pages().map(|(_, p)| p).collect();
    let at = order.iter().position(|p| p.html() == path).unwrap_or(0);
    out.push_str("          <nav class=\"docs-next\" aria-label=\"Previous and next page\">\n");
    let mut step = |label: &str, class: &str, to: Option<&&Entry>| {
        if let Some(p) = to {
            let _ = writeln!(
                out,
                "            <a class=\"{class}\" rel=\"{class}\" href=\"{}\"><span>{label}</span>{}</a>",
                relative(path, &p.html()),
                escape(&p.title)
            );
        }
    };
    step(
        "Previous",
        "prev",
        at.checked_sub(1).and_then(|i| order.get(i)),
    );
    step("Next", "next", order.get(at + 1));
    out.push_str("          </nav>\n          <p class=\"docs-meta\">");
    if let Some(day) = page.updated {
        let _ = write!(
            out,
            "<span>Last updated <time datetime=\"{day}\">{}</time></span> ",
            long_date(day)
        );
    }
    match &page.entry.made_from {
        Some(code) => {
            let _ = write!(
                out,
                "<a href=\"{REPOSITORY}/blob/main/{0}\">Made from {0}</a>",
                escape(code)
            );
        }
        None => {
            let _ = write!(
                out,
                "<a href=\"{REPOSITORY}/edit/main/docs/{}\">Edit this page</a>",
                page.entry.file
            );
        }
    }
    let _ = write!(
        out,
        " <a href=\"{}\">Something wrong on this page?</a> <span>These docs describe lumap {}</span>",
        escape(&report(&page.entry.title, path)),
        escape(page.version)
    );
    out.push_str("</p>\n        </footer>\n");
    out
}

/// A new issue on GitHub with the page filled in. A plain link: the site itself asks nobody and
/// keeps nothing.
fn report(title: &str, path: &str) -> String {
    format!(
        "{REPOSITORY}/issues/new?labels=docs&title={}&body={}",
        encode(&format!("Docs: {title}")),
        encode(&format!(
            "Page: {ADDRESS}{path}\n\nWhat is wrong, or what did you look for and not find?\n\n"
        ))
    )
}

/// `text` inside an address.
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// `2026-12-15` as "15 December 2026".
pub fn long_date(day: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let parts: Vec<&str> = day.split('-').collect();
    let [year, month, date] = parts[..] else {
        return day.to_string();
    };
    let name = month
        .parse::<usize>()
        .ok()
        .and_then(|m| MONTHS.get(m.wrapping_sub(1)));
    match name {
        Some(name) => format!("{} {name} {year}", date.trim_start_matches('0')),
        None => day.to_string(),
    }
}

/// The document round `main`: head, header and footer, with every address made relative to
/// `path`, so the pages also work from a folder on a disk.
fn document(path: &str, title: &str, description: &str, main: &str) -> String {
    let at = |to: &str| relative(path, to);
    let (title, description) = (escape(title), escape(description));
    format!(
        r##"<!doctype html>
<html lang="en" class="no-js">
<!-- Made by `cargo xtask docs` from docs/. Change the Markdown or docs/nav.json, not this file. -->
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <meta name="description" content="{description}">
  <meta name="robots" content="index,follow">
  <meta name="color-scheme" content="dark">
  <meta name="theme-color" content="#080A09">
  <meta property="og:title" content="{title}">
  <meta property="og:description" content="{description}">
  <meta property="og:type" content="article">
  <meta property="og:url" content="{ADDRESS}{path}">
  <meta property="og:image" content="{ADDRESS}images/editor.png">
  <meta name="twitter:card" content="summary_large_image">
  <link rel="canonical" href="{ADDRESS}{path}">
  <link rel="icon" href="{icon}" type="image/svg+xml">
  <link rel="stylesheet" href="{styles}">
  <link rel="stylesheet" href="{docs_styles}">
  <script>document.documentElement.classList.replace("no-js","js");</script>
  <title>{title}</title>
</head>
<body class="docs">
  <a class="skip-link" href="#main">Skip to content</a>
  <div class="ambient ambient-one" aria-hidden="true"></div>
  <div class="ambient ambient-two" aria-hidden="true"></div>
  <header class="site-header">
    <div class="container nav-wrap">
      <a class="brand" href="{home}" aria-label="lumap home, by REX Technologies">
        <span class="brand-mark" aria-hidden="true"><svg viewBox="0 0 32 32"><path d="M8 16 29 7.5v17z" fill="#D7FF3F" opacity=".92"/><circle cx="8" cy="16" r="3" fill="#F2F5EE"/></svg></span>
        <span class="brand-lockup"><span class="brand-company">REX Technologies</span><span class="brand-name">lumap · docs</span></span>
      </a>
      <button class="menu-button" type="button" aria-expanded="false" aria-controls="site-nav">
        <span class="sr-only">Toggle navigation</span><span></span><span></span>
      </button>
      <nav id="site-nav" class="site-nav" aria-label="Site">
        <a href="{home}">Overview</a>
        <a href="{docs}" aria-current="page">Docs</a>
        <a href="{home}#looks">Looks</a>
        <a href="{home}#install">Download</a>
        <a class="nav-github" href="{REPOSITORY}">GitHub</a>
      </nav>
    </div>
  </header>

  <main id="main" class="container" tabindex="-1">
    <p id="copy-status" class="sr-only" aria-live="polite"></p>
{main}  </main>

  <footer class="site-footer">
    <div class="container footer-wrap">
      <span>© <span id="year">2026</span> REX Technologies · lumap</span>
      <span><a href="{REPOSITORY}/blob/main/LICENSE.md">Free for noncommercial use</a></span>
      <span class="footer-links"><a href="{home}">Product home</a><a href="{docs}">All docs</a><a href="{REPOSITORY}/releases">Releases</a><a href="#main">Back to top</a></span>
    </div>
  </footer>
  <script type="module" src="{script}"></script>
  <script type="module" src="{docs_script}"></script>
  <script type="module" src="{search_script}"></script>
  <script type="module" src="{terms_script}"></script>
</body>
</html>
"##,
        icon = at("favicon.svg"),
        styles = at("styles.css"),
        docs_styles = at("docs.css"),
        script = at("app.js"),
        docs_script = at("docs.js"),
        search_script = at("search.js"),
        terms_script = at("terms.js"),
        home = at("index.html"),
        docs = at("docs.html"),
    )
}
