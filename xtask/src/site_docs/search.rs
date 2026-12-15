//! `site/docs/search.json`: the text of every docs page, cut at its headings, for the search box
//! (`site/search.js`). It is a file of the website like any other; there is no search service.

use super::markdown::{Heading, Passage};
use super::nav::{Entry, Section};

/// One page: its section, title and address from `docs/`, then its headings in order, each as
/// the heading, its id, and the text under it. The first has no heading: it is the page itself.
#[derive(Debug, serde::Serialize)]
pub struct Page {
    section: String,
    title: String,
    url: String,
    parts: Vec<(String, String, String)>,
}

/// What the search knows of a page.
pub fn page(section: &Section, entry: &Entry, headings: &[Heading], passages: &[Passage]) -> Page {
    let parts = headings
        .iter()
        .enumerate()
        .map(|(i, heading)| {
            let text: Vec<&str> = passages
                .iter()
                .filter(|p| p.heading == i)
                .flat_map(|p| p.text.split_whitespace())
                .collect();
            let (name, id) = if i == 0 {
                (String::new(), String::new())
            } else {
                (heading.text.clone(), heading.id.clone())
            };
            (name, id, text.join(" "))
        })
        .collect();
    let html = entry.html();
    Page {
        section: section.title.clone(),
        title: entry.title.clone(),
        url: html.strip_prefix("docs/").unwrap_or(&html).to_string(),
        parts,
    }
}

/// The file, a page to a line so that a change to one page is a change to one line.
///
/// # Errors
///
/// When a page cannot be written as JSON, which no text does.
pub fn file(pages: &[Page]) -> serde_json::Result<String> {
    let lines = pages
        .iter()
        .map(serde_json::to_string)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(format!("{{\"pages\":[\n{}\n]}}\n", lines.join(",\n")))
}
