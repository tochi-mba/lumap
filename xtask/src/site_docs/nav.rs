//! `docs/nav.json`: the tree of the docs, which page is in which section and in what order.

use serde::Deserialize;

/// The whole manifest.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nav {
    /// What the file is, for whoever opens it.
    #[serde(rename = "about")]
    pub _about: String,
    /// The sections, in reading order.
    pub sections: Vec<Section>,
    /// Markdown under `docs/` that is not on the website, and why.
    pub left_out: Vec<LeftOut>,
    /// Old addresses kept as a list of links to where the text went. No page may link to one.
    #[serde(default)]
    pub moved: Vec<String>,
}

/// One section of the tree.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// Its name.
    pub title: String,
    /// One line for its card on the front page.
    pub description: String,
    /// The id its card carries, so old links to `docs.html#...` still land.
    pub anchor: String,
    /// Its pages, in reading order.
    pub pages: Vec<Entry>,
}

/// One page.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// The Markdown file, from `docs/`.
    pub file: String,
    /// Its title, the same as its `# heading`.
    pub title: String,
    /// One line on what it is for: the front page and search engines show it.
    pub description: String,
    /// An id its line on the front page carries, for an old link.
    #[serde(default)]
    pub anchor: Option<String>,
    /// For a page the code writes: the file to change instead of the Markdown, from the
    /// repository root.
    #[serde(default)]
    pub made_from: Option<String>,
}

/// A file kept off the website.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeftOut {
    /// The file, or a folder ending in `/`, from `docs/`.
    pub file: String,
    /// Why, for the next reader.
    pub why: String,
}

impl Entry {
    /// Where the page is on the website, from `site/`.
    pub fn html(&self) -> String {
        format!("docs/{}.html", self.file.trim_end_matches(".md"))
    }
}

impl Nav {
    /// Every page with its section, in reading order.
    pub fn pages(&self) -> impl Iterator<Item = (&Section, &Entry)> {
        self.sections
            .iter()
            .flat_map(|s| s.pages.iter().map(move |p| (s, p)))
    }

    /// The page made from `file`.
    pub fn page(&self, file: &str) -> Option<&Entry> {
        self.pages().map(|(_, p)| p).find(|p| p.file == file)
    }

    fn off_the_site(&self, file: &str) -> bool {
        self.moved.iter().any(|m| m == file)
            || self
                .left_out
                .iter()
                .any(|l| l.file == file || (l.file.ends_with('/') && file.starts_with(&l.file)))
    }

    /// What is wrong with the manifest, given every Markdown file under `docs/`.
    pub fn problems(&self, files: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen: Vec<&str> = Vec::new();
        for (_, p) in self.pages() {
            if !files.contains(&p.file) {
                out.push(format!("docs/nav.json: docs/{} does not exist", p.file));
            }
            if seen.contains(&p.file.as_str()) {
                out.push(format!("docs/nav.json: docs/{} is listed twice", p.file));
            }
            if self.off_the_site(&p.file) {
                out.push(format!(
                    "docs/nav.json: docs/{} is both a page and left out",
                    p.file
                ));
            }
            if p.description.len() < 20 {
                out.push(format!(
                    "docs/nav.json: docs/{} needs a description of one sentence",
                    p.file
                ));
            }
            seen.push(&p.file);
        }
        for l in &self.left_out {
            if l.why.trim().is_empty() {
                out.push(format!("docs/nav.json: say why {} is left out", l.file));
            }
        }
        for f in files {
            if self.page(f).is_none() && !self.off_the_site(f) {
                out.push(format!(
                    "docs/{f} is not in docs/nav.json: add it to a section, or to left_out with the reason"
                ));
            }
        }
        out
    }
}
