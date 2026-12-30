//! `cargo xtask docs`: the website's docs, made from the Markdown in `docs/`.
//!
//! GitHub Pages has no build step, so the HTML is committed: people change `docs/**/*.md` and
//! `docs/nav.json`, run `cargo xtask docs`, and commit what it wrote under `site/`. The glossary is
//! made too, from `docs/terms.json`.
//! `cargo xtask check-site-docs` (part of `cargo xtask ci`) makes the same files in memory and
//! fails when one on disk differs, when a guide is missing from the manifest, when a link or
//! a heading a page points at does not exist, and when a name is explained nowhere (`names.rs`).

mod links;
pub mod markdown;
mod names;
mod nav;
pub mod picture;
mod search;
mod shell;
mod terms;
pub mod version;

pub use names::ORDINARY;

use anyhow::Context as _;
use markdown::{Heading, Picture, Resolve, TermLink};
use nav::Nav;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

/// Where the repository is read by a person.
pub const REPOSITORY: &str = "https://github.com/tochi-mba/lumap";
/// Where the website is.
pub const ADDRESS: &str = "https://tochi-mba.github.io/lumap/";

/// A Markdown file, read.
#[derive(Debug)]
struct Source {
    /// What its front matter says.
    front: Front,
    /// The text, with the front matter's lines left blank so line numbers hold.
    text: String,
    headings: Vec<Heading>,
}

/// The lines between `---` at the top of a page.
#[derive(Debug, Default, PartialEq, Eq)]
struct Front {
    /// The day the text last changed, `2026-12-15`.
    updated: Option<String>,
    /// Pages to offer under the text, from this page, as in a link.
    related: Vec<String>,
}

/// Splits the front matter off, checking what it holds.
fn front_matter(text: &str) -> Result<(Front, String), String> {
    let Some(rest) = text.strip_prefix("---\n") else {
        return Ok((Front::default(), text.to_string()));
    };
    let end = rest
        .find("\n---\n")
        .ok_or("the front matter has no closing ---")?;
    let mut front = Front::default();
    for line in rest[..end].lines() {
        let (key, value) = line
            .split_once(':')
            .ok_or_else(|| format!("the front matter line {line:?} is not `key: value`"))?;
        let value = value.trim();
        match key.trim() {
            "updated" if is_date(value) => front.updated = Some(value.to_string()),
            "updated" => return Err(format!("updated: {value:?} is not a date like 2026-12-15")),
            "related" => {
                front.related = value
                    .trim_matches(['[', ']'])
                    .split(',')
                    .map(|v| v.trim().to_string())
                    .filter(|v| !v.is_empty())
                    .collect();
            }
            other => return Err(format!("the front matter has no key {other:?}")),
        }
    }
    let body = &rest[end + "\n---\n".len()..];
    let blank = "\n".repeat(rest[..end].lines().count() + 2);
    Ok((front, blank + body))
}

/// Whether `text` is a day written `2026-12-15`.
pub fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let number = |i: usize, len: usize| {
        parts
            .get(i)
            .filter(|p| p.len() == len)
            .and_then(|p| p.parse::<u32>().ok())
    };
    parts.len() == 3
        && number(0, 4).is_some()
        && number(1, 2).is_some_and(|m| (1..=12).contains(&m))
        && number(2, 2).is_some_and(|d| (1..=31).contains(&d))
}

/// `to` as a page at `from` names it; both are paths from `site/`.
fn relative(from: &str, to: &str) -> String {
    let from: Vec<&str> = from.split('/').collect();
    let to: Vec<&str> = to.split('/').collect();
    let folders = from.len() - 1;
    let same = from[..folders]
        .iter()
        .zip(&to[..to.len() - 1])
        .take_while(|(a, b)| a == b)
        .count();
    let mut out = "../".repeat(folders - same);
    out.push_str(&to[same..].join("/"));
    out
}

/// `path` as seen from the folder of `file`, both from the repository root. None when it
/// climbs out of the repository.
fn join(file: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// Resolves the links and pictures of one page.
struct PageLinks<'a> {
    root: &'a Path,
    nav: &'a Nav,
    sources: &'a BTreeMap<String, Source>,
    /// The page, from `docs/`.
    file: &'a str,
    /// The page, from `site/`.
    html: String,
    terms: &'a [terms::Term],
    /// The ids of the glossary's entries.
    entries: &'a [String],
    /// Pictures the page shows: where in `site/` to what is in them.
    pictures: &'a mut BTreeMap<String, Vec<u8>>,
}

impl Resolve for PageLinks<'_> {
    fn link(&mut self, href: &str) -> Result<String, String> {
        if href.starts_with("https://") || href.starts_with("mailto:") {
            return Ok(href.to_string());
        }
        if href.contains("://") {
            return Err(format!("the link {href} is not https"));
        }
        let (path, anchor) = href
            .split_once('#')
            .map_or((href, None), |(p, a)| (p, Some(a)));
        let here = format!("docs/{}", self.file);
        let target = if path.is_empty() {
            here.clone()
        } else {
            join(&here, path).ok_or_else(|| format!("the link {href} leaves the repository"))?
        };
        let doc = target.strip_prefix("docs/").unwrap_or_default();
        let hash = anchor.map(|a| format!("#{a}")).unwrap_or_default();
        if let Some(entry) = self.nav.page(doc) {
            if let Some(a) = anchor {
                let known = self
                    .sources
                    .get(doc)
                    .is_some_and(|s| s.headings.iter().any(|h| h.id == a));
                if !known {
                    return Err(format!("docs/{doc} has no heading #{a}"));
                }
            }
            if path.is_empty() {
                return Ok(hash);
            }
            return Ok(relative(&self.html, &entry.html()) + &hash);
        }
        if self.nav.moved.iter().any(|m| m == doc) {
            return Err(format!(
                "docs/{doc} only says where its text went; link to the page that has it"
            ));
        }
        let on_disk = self.root.join(&target);
        if !on_disk.exists() {
            return Err(format!(
                "the link {href} goes to {target}, which does not exist"
            ));
        }
        let kind = if on_disk.is_dir() { "tree" } else { "blob" };
        Ok(format!("{REPOSITORY}/{kind}/main/{target}{hash}"))
    }

    fn picture(&mut self, src: &str) -> Result<Picture, String> {
        let path = join(&format!("docs/{}", self.file), src)
            .ok_or_else(|| format!("the picture {src} is outside the repository"))?;
        let name = path
            .strip_prefix("docs/images/")
            .ok_or_else(|| format!("the picture {src} is not in docs/images"))?;
        let bytes = std::fs::read(self.root.join(&path))
            .map_err(|_| format!("the picture {path} does not exist"))?;
        let size = picture::size(&bytes)
            .ok_or_else(|| format!("{path} is not a PNG, JPEG, GIF or WebP picture"))?;
        let to = format!("images/{name}");
        let src = relative(&self.html, &to);
        self.pictures.insert(to, bytes);
        Ok(Picture { src, size })
    }

    fn entry(&self, href: &str, words: &str) -> Option<String> {
        let (path, id) = href.split_once('#').unwrap_or((href, ""));
        let target = join(&format!("docs/{}", self.file), path)?;
        if target.strip_prefix("docs/") == Some(terms::PAGE) {
            return self.entries.iter().find(|e| *e == id).cloned();
        }
        if self.file == terms::PAGE {
            return None;
        }
        // A writer linked the word to the place that explains it: the same as a made link.
        let (range, at) = links::mentions(words, self.terms).into_iter().next()?;
        let place = format!("docs/{}", self.terms[at].target().0);
        let whole = range == (0..words.len()) && place == target;
        whole.then(|| self.entries.get(at).cloned()).flatten()
    }
}

/// The links `source` gets by itself, with their addresses from the page at `html`.
fn term_links(
    entry: &nav::Entry,
    source: &Source,
    terms: &[terms::Term],
    entries: &[String],
    nav: &Nav,
) -> Vec<TermLink> {
    let page = links::PageOf {
        file: &entry.file,
        headings: &source.headings,
        entries: (entry.file == terms::PAGE).then_some(entries),
    };
    links::marks(&source.text, page, terms)
        .into_iter()
        .filter_map(|mark| {
            let (file, heading) = terms[mark.term].target();
            let hash = heading.map(|h| format!("#{h}")).unwrap_or_default();
            let to = nav.page(file)?.html();
            let href = if file == entry.file && !hash.is_empty() {
                hash
            } else {
                relative(&entry.html(), &to) + &hash
            };
            Some(TermLink {
                open: mark.open,
                close: mark.close,
                href,
                id: entries.get(mark.term)?.clone(),
            })
        })
        .collect()
}

/// Every `.md` under `dir`, as paths from it, sorted.
pub fn markdown_files(dir: &Path) -> anyhow::Result<Vec<String>> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) -> anyhow::Result<()> {
        for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
            let entry = entry?;
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                walk(&entry.path(), &format!("{name}/"), out)?;
            } else if Path::new(&name).extension().is_some_and(|e| e == "md") {
                out.push(name);
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, "", &mut out)?;
    out.sort();
    Ok(out)
}

fn read(path: &Path) -> anyhow::Result<String> {
    Ok(std::fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?
        .replace("\r\n", "\n"))
}

/// What `docs/` makes.
#[derive(Debug)]
struct Made {
    /// Everything the website's docs are made of, by its path from `site/`.
    site: BTreeMap<String, Vec<u8>>,
    /// The Markdown of the glossary.
    glossary: String,
    /// Every problem found on the way.
    problems: Vec<String>,
    /// The terms and the pages, for [`name_problems`].
    terms: Vec<terms::Term>,
    sources: BTreeMap<String, Source>,
}

/// Every name that has no explanation and is not marked ordinary, and the rest that keeps the
/// list of terms true.
fn name_problems(root: &Path, made: &Made) -> anyhow::Result<Vec<String>> {
    let mut found = names::of_the_app(root)?;
    let mut out = Vec::new();
    let mut pages = Vec::new();
    for (file, source) in &made.sources {
        if file != terms::PAGE {
            names::on_page(&mut found, &format!("docs/{file}"), &source.text);
            out.extend(names::astray(file, &source.text, &made.terms));
            pages.push(source.text.as_str());
        }
    }
    let ordinary = read(&root.join(ORDINARY)).unwrap_or_default();
    out.extend(names::problems(&found, &ordinary, &made.terms));
    out.extend(names::unused(&made.terms, &pages));
    out.extend(crate::em_dashes::em_dash_violations(root)?);
    Ok(out)
}

/// Every page of the manifest, read and split. The glossary is the one just made.
fn read_pages(
    docs: &Path,
    nav: &Nav,
    glossary: &str,
    problems: &mut Vec<String>,
) -> BTreeMap<String, Source> {
    let mut sources = BTreeMap::new();
    for (_, entry) in nav.pages() {
        let text = if entry.file == terms::PAGE {
            glossary.to_string()
        } else if let Ok(text) = read(&docs.join(&entry.file)) {
            text
        } else {
            continue; // Named above.
        };
        let (front, text) = front_matter(&text).unwrap_or_else(|why| {
            problems.push(format!("docs/{}:1: {why}", entry.file));
            (Front::default(), text)
        });
        let headings = markdown::headings(&text);
        problems.extend(heading_problems(entry, &headings));
        if front.updated.is_none() {
            problems.push(format!(
                "docs/{}: the front matter has no `updated: 2026-12-15`",
                entry.file
            ));
        }
        sources.insert(
            entry.file.clone(),
            Source {
                front,
                text,
                headings,
            },
        );
    }
    sources
}

/// The pages that use each term, in the manifest's order. The glossary has every one of them.
fn used_on<'a>(
    nav: &'a Nav,
    sources: &BTreeMap<String, Source>,
    terms: &[terms::Term],
    entries: &[String],
) -> Vec<Vec<&'a nav::Entry>> {
    let mut out = vec![Vec::new(); terms.len()];
    for (_, entry) in nav.pages().filter(|(_, e)| e.file != terms::PAGE) {
        if let Some(source) = sources.get(&entry.file) {
            for at in links::used(&source.text, terms, entries) {
                out[at].push(entry);
            }
        }
    }
    out
}

/// The pages the front matter offers under the text.
fn related_pages<'a>(
    nav: &'a Nav,
    entry: &nav::Entry,
    source: &Source,
    problems: &mut Vec<String>,
) -> Vec<&'a nav::Entry> {
    let mut related = Vec::new();
    for to in &source.front.related {
        let file = join(&format!("docs/{}", entry.file), to).unwrap_or_default();
        match nav.page(file.strip_prefix("docs/").unwrap_or_default()) {
            Some(page) => related.push(page),
            None => problems.push(format!(
                "docs/{}:1: related: {to} is not a page of docs/nav.json",
                entry.file
            )),
        }
    }
    related
}

/// Makes the website's docs in memory.
///
/// # Errors
///
/// When a file cannot be read or `docs/nav.json` does not parse.
fn build(root: &Path) -> anyhow::Result<Made> {
    let docs = root.join("docs");
    let nav: Nav = serde_json::from_str(&read(&docs.join("nav.json"))?)
        .context("docs/nav.json does not parse")?;
    let cargo = read(&root.join("Cargo.toml"))?;
    let version = version::of_workspace(&cargo).context("no version in the root Cargo.toml")?;
    let version = version.as_str();
    let mut problems = nav.problems(&markdown_files(&docs)?);
    problems.extend(version::problems(
        version,
        &read(&root.join("site/index.html"))?,
        &nav,
    ));
    let terms =
        terms::read(&read(&docs.join("terms.json"))?).context("docs/terms.json does not parse")?;
    let on_disk = read(&docs.join(terms::PAGE)).unwrap_or_default();
    let draft = terms::glossary(&on_disk, &terms, &nav, &[]);
    let entries = terms::ids(&draft);
    let mut sources = read_pages(&docs, &nav, &draft, &mut problems);
    let glossary = terms::glossary(
        &on_disk,
        &terms,
        &nav,
        &used_on(&nav, &sources, &terms, &entries),
    );
    if let (Some(page), Ok((_, text))) = (sources.get_mut(terms::PAGE), front_matter(&glossary)) {
        page.text = text;
    }
    problems.extend(terms::problems(&terms, |page| {
        sources.get(page).map(|s: &Source| s.headings.as_slice())
    }));
    let mut out = BTreeMap::new();
    let mut pictures = BTreeMap::new();
    let mut found = Vec::new();
    for (section, entry) in nav.pages() {
        let Some(source) = sources.get(&entry.file) else {
            continue;
        };
        let mut links = PageLinks {
            root,
            nav: &nav,
            sources: &sources,
            file: &entry.file,
            html: entry.html(),
            terms: &terms,
            entries: &entries,
            pictures: &mut pictures,
        };
        let mut body = markdown::render(
            &source.text,
            &source.headings,
            &term_links(entry, source, &terms, &entries, &nav),
            &mut links,
        );
        if entry.file == terms::PAGE {
            // The pages that use a word are quieter than what it means.
            let quiet = format!("<p class=\"used-on\">{}", terms::USED_ON);
            body.html = body.html.replace(&format!("<p>{}", terms::USED_ON), &quiet);
        }
        for (line, why) in &body.problems {
            problems.push(format!("docs/{}:{line}: {why}", entry.file));
        }
        found.push(search::page(
            section,
            entry,
            &source.headings,
            &body.passages,
        ));
        let related = related_pages(&nav, entry, source, &mut problems);
        let page = shell::Page {
            section,
            entry,
            headings: &source.headings,
            body: &body.html,
            updated: source.front.updated.as_deref(),
            related: &related,
            version,
        };
        out.insert(entry.html(), shell::page(&nav, &page).into_bytes());
    }
    out.append(&mut pictures);
    out.insert(
        "docs/search.json".into(),
        search::file(&search::words(&terms, &nav), &found)?.into_bytes(),
    );
    out.insert(
        "terms.json".into(),
        terms::file(&terms, &entries)?.into_bytes(),
    );
    out.insert("docs.html".into(), shell::front(&nav, version).into_bytes());
    out.insert("sitemap.xml".into(), sitemap(root, &nav)?.into_bytes());
    Ok(Made {
        site: out,
        glossary,
        problems,
        terms,
        sources,
    })
}

/// A page starts with its title, which is the manifest's, and has no other `h1`; levels are
/// not skipped, because a screen reader moves by them.
fn heading_problems(entry: &nav::Entry, headings: &[Heading]) -> Vec<String> {
    let mut out = Vec::new();
    match headings.first() {
        Some(h) if h.level == 1 && h.text == entry.title => {}
        Some(h) if h.level == 1 => out.push(format!(
            "docs/{}: the title is {:?} and docs/nav.json says {:?}",
            entry.file, h.text, entry.title
        )),
        _ => out.push(format!(
            "docs/{}: the page does not start with a # title",
            entry.file
        )),
    }
    for pair in headings.windows(2) {
        if pair[1].level == 1 {
            out.push(format!(
                "docs/{}: {:?} is a second # title",
                entry.file, pair[1].text
            ));
        } else if pair[1].level > pair[0].level + 1 {
            out.push(format!(
                "docs/{}: {:?} skips a heading level",
                entry.file, pair[1].text
            ));
        }
    }
    out
}

fn sitemap(root: &Path, nav: &Nav) -> anyhow::Result<String> {
    let mut pages = vec![String::new(), "docs.html".to_string()];
    let site = root.join("site");
    for entry in std::fs::read_dir(&site).with_context(|| format!("reading {}", site.display()))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        let special = matches!(name.as_str(), "index.html" | "404.html" | "docs.html");
        if !special
            && !name.starts_with('_')
            && Path::new(&name).extension().is_some_and(|e| e == "html")
        {
            pages.push(name);
        }
    }
    pages[2..].sort();
    pages.extend(nav.pages().map(|(_, p)| {
        let path = p.html();
        path.strip_suffix("/index.html")
            .map_or_else(|| path.clone(), |folder| format!("{folder}/"))
    }));
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for page in pages {
        let _ = writeln!(out, "  <url><loc>{ADDRESS}{page}</loc></url>");
    }
    out.push_str("</urlset>\n");
    Ok(out)
}

/// Files under `site/docs/` that no page makes any more.
fn leftovers(root: &Path, made: &BTreeMap<String, Vec<u8>>) -> anyhow::Result<Vec<String>> {
    let mut out = Vec::new();
    let mut stack = vec!["docs".to_string()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(root.join("site").join(&dir)) else {
            continue;
        };
        for entry in entries {
            let entry = entry?;
            let path = format!("{dir}/{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                stack.push(path);
            } else if !made.contains_key(&path) {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Whether two files are the same; a checkout may have given text `\r\n` endings.
fn same(path: &str, on_disk: &[u8], made: &[u8]) -> bool {
    if path.starts_with("images/") {
        return on_disk == made;
    }
    String::from_utf8_lossy(on_disk).replace("\r\n", "\n") == String::from_utf8_lossy(made)
}

/// `cargo xtask docs` (`write`) and `cargo xtask check-site-docs`.
///
/// # Errors
///
/// When a page has a problem (nothing is written then), a file cannot be read or written, or,
/// when checking, the committed site is not what the Markdown makes.
pub fn run(root: &Path, write: bool) -> anyhow::Result<()> {
    println!("==> the website's docs");
    let mut made = build(root)?;
    if !write {
        let names = name_problems(root, &made)?;
        made.problems.extend(names);
    }
    let Made {
        site: files,
        glossary,
        problems,
        ..
    } = made;
    if !problems.is_empty() {
        anyhow::bail!(
            "{} problem(s) in the docs:\n  {}",
            problems.len(),
            problems.join("\n  ")
        );
    }
    let page = root.join("docs").join(terms::PAGE);
    if !read(&page).is_ok_and(|on_disk| on_disk == glossary) {
        if !write {
            anyhow::bail!(
                "docs/{} is not what docs/terms.json makes; change the list, run `cargo xtask docs` and commit both",
                terms::PAGE
            );
        }
        std::fs::write(&page, &glossary).with_context(|| format!("writing {}", page.display()))?;
    }
    let site = root.join("site");
    let mut stale: Vec<String> = files
        .iter()
        .filter(|(path, made)| {
            !std::fs::read(site.join(path)).is_ok_and(|on_disk| same(path, &on_disk, made))
        })
        .map(|(path, _)| path.clone())
        .collect();
    let old = leftovers(root, &files)?;
    if write {
        for path in &stale {
            let to = site.join(path);
            if let Some(dir) = to.parent() {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("making {}", dir.display()))?;
            }
            std::fs::write(&to, &files[path])
                .with_context(|| format!("writing {}", to.display()))?;
        }
        for path in &old {
            std::fs::remove_file(site.join(path)).with_context(|| format!("removing {path}"))?;
        }
        println!(
            "==> {} files, {} written, {} removed",
            files.len(),
            stale.len(),
            old.len()
        );
        return Ok(());
    }
    stale.extend(old);
    if !stale.is_empty() {
        anyhow::bail!(
            "site/ is not what docs/ makes ({}); run `cargo xtask docs` and commit what it writes",
            stale.join(", ")
        );
    }
    println!("==> the website's docs are current ({} files)", files.len());
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod links_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod names_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod terms_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
