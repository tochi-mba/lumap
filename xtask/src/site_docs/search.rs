//! `site/docs/search.json`: the text of every docs page, cut at its headings, for the search box
//! (`site/search.js`). It is a file of the website like any other; there is no search service.

use super::markdown::{Heading, Passage};
use super::nav::{Entry, Nav, Section};
use super::terms::{self, Term};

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
            let mut text = text.join(" ");
            if entry.file == terms::PAGE {
                // The pages that use a word are no answer to a question about another.
                text.truncate(text.find(terms::USED_ON).unwrap_or(text.len()));
            }
            (name, id, text.trim_end().to_string())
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

/// A term for the search: its name, its other spellings, what it means, and where it is explained.
type Word<'a> = (&'a str, Vec<&'a str>, &'a str, String);

/// The terms as the search shows them, before the pages.
pub fn words<'a>(terms: &'a [Term], nav: &Nav) -> Vec<Word<'a>> {
    terms
        .iter()
        .filter_map(|term| {
            let (page, heading) = term.target();
            let html = nav.page(page)?.html();
            let hash = heading.map(|h| format!("#{h}")).unwrap_or_default();
            let url = html.strip_prefix("docs/").unwrap_or(&html).to_string() + &hash;
            Some((
                term.name.as_str(),
                term.typed().skip(1).collect(),
                term.says.as_str(),
                url,
            ))
        })
        .collect()
}

/// The file, a page or a term to a line so that a change to one is a change to one line.
///
/// # Errors
///
/// When a page cannot be written as JSON, which no text does.
pub fn file(words: &[Word<'_>], pages: &[Page]) -> serde_json::Result<String> {
    fn lines(list: &[impl serde::Serialize]) -> serde_json::Result<String> {
        let lines = list.iter().map(serde_json::to_string);
        Ok(lines.collect::<Result<Vec<_>, _>>()?.join(",\n"))
    }
    Ok(format!(
        "{{\"terms\":[\n{}\n],\"pages\":[\n{}\n]}}\n",
        lines(words)?,
        lines(pages)?
    ))
}
