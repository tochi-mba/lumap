//! The one list of lumap's named things, `docs/terms.json`, read once for every screen.
//!
//! The docs, the editor's hover text and "?" links, the Controller Lamp tiles and the phone
//! remote's "?" all explain a name with the same sentence (`says`) and send the reader to the
//! same place (`goes_to`), because they all read this list. Nobody keeps a second copy.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// The public docs site, where the online copy of every page lives.
pub const DOCS_SITE_ROOT: &str = "https://tochi-mba.github.io/lumap/";
/// The root of the docs pages on the public site.
pub const DOCS_BASE_URL: &str = "https://tochi-mba.github.io/lumap/docs/";

const TERMS_JSON: &str = include_str!("../../../docs/terms.json");

/// One named thing and where it is explained.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Term {
    /// The name as the app and the docs write it.
    pub name: String,
    /// Other spellings and older names that mean the same thing.
    #[serde(default)]
    pub also: Vec<String>,
    /// How the name is used: `N` a named thing, `W` an ordinary word with a meaning here,
    /// `H` a heading-level idea.
    #[serde(default)]
    pub how: String,
    /// The docs page that explains it: `page.md` or `page.md#heading`.
    pub goes_to: String,
    /// The one sentence that says what it is.
    pub says: String,
}

static TERMS: OnceLock<Vec<Term>> = OnceLock::new();

/// Every term of `docs/terms.json`, in its order. Empty only if the embedded list does not
/// parse, which a test rules out.
#[must_use]
pub fn all() -> &'static [Term] {
    TERMS
        .get_or_init(|| match serde_json::from_str(TERMS_JSON) {
            Ok(terms) => terms,
            Err(err) => {
                log::error!("failed to parse embedded docs/terms.json: {err}");
                Vec::new()
            }
        })
        .as_slice()
}

/// The term named `query` (by `name`, else by one of its `also`), case and outer spaces
/// ignored.
#[must_use]
pub fn lookup(query: &str) -> Option<&'static Term> {
    let q = query.trim();
    all()
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(q))
        .or_else(|| {
            all()
                .iter()
                .find(|t| t.also.iter().any(|a| a.eq_ignore_ascii_case(q)))
        })
}

/// The sentence that explains `query`, if the list knows it.
#[must_use]
pub fn says(query: &str) -> Option<&'static str> {
    lookup(query).map(|t| t.says.as_str())
}

/// Splits a docs target into its page and its heading (an empty heading is none).
#[must_use]
pub fn split_target(target: &str) -> (&str, Option<&str>) {
    target
        .split_once('#')
        .map_or((target, None), |(p, f)| (p, (!f.is_empty()).then_some(f)))
}

/// The page of a docs target as its `.html` file, relative to the docs root.
#[must_use]
pub fn html_page(page: &str) -> String {
    if let Some(stem) = page.strip_suffix(".md") {
        format!("{stem}.html")
    } else if std::path::Path::new(page)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html"))
    {
        page.to_string()
    } else {
        format!("{page}.html")
    }
}

/// The public site's address of a docs target (`page.md` or `page.md#heading`). A target that
/// is already a web address is returned as it is.
#[must_use]
pub fn online_url(target: &str) -> String {
    if target.starts_with("https://") || target.starts_with("http://") {
        return target.to_string();
    }
    let (page, frag) = split_target(target);
    let html = html_page(page);
    let mut url = if html == "docs.html" {
        format!("{DOCS_SITE_ROOT}docs.html")
    } else {
        format!("{DOCS_BASE_URL}{html}")
    };
    if let Some(f) = frag {
        url.push('#');
        url.push_str(f);
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_list_parses_and_every_term_says_something() {
        let raw: Vec<serde_json::Value> =
            serde_json::from_str(TERMS_JSON).unwrap_or_else(|e| panic!("terms.json: {e}"));
        assert_eq!(all().len(), raw.len());
        assert!(!all().is_empty());
        for term in all() {
            assert!(!term.name.trim().is_empty());
            assert!(!term.says.trim().is_empty(), "{} says nothing", term.name);
            assert!(
                !term.goes_to.trim().is_empty(),
                "{} goes nowhere",
                term.name
            );
        }
    }

    #[test]
    fn lookup_finds_names_and_older_names_whatever_the_case() {
        let go = lookup(" go ").unwrap_or_else(|| panic!("GO is in the list"));
        assert_eq!(go.name, "GO");
        assert_eq!(says("GO"), Some(go.says.as_str()));
        let mote = lookup("mote pet").unwrap_or_else(|| panic!("Mote Pet is an older name"));
        assert_eq!(mote.name, "Mote");
        assert_eq!(lookup("No such thing at all"), None);
        assert_eq!(says("No such thing at all"), None);
    }

    #[test]
    fn targets_become_public_addresses() {
        assert_eq!(
            online_url("perform/control.md#midi-learn"),
            "https://tochi-mba.github.io/lumap/docs/perform/control.html#midi-learn"
        );
        assert_eq!(
            online_url("perform/cues.md#"),
            "https://tochi-mba.github.io/lumap/docs/perform/cues.html"
        );
        assert_eq!(
            online_url("site/page.html"),
            "https://tochi-mba.github.io/lumap/docs/site/page.html"
        );
        assert_eq!(
            online_url("rig/camera"),
            "https://tochi-mba.github.io/lumap/docs/rig/camera.html"
        );
        assert_eq!(
            online_url("docs.html"),
            "https://tochi-mba.github.io/lumap/docs.html"
        );
        assert_eq!(online_url("https://example.org/x"), "https://example.org/x");
        assert_eq!(online_url("http://example.org/x"), "http://example.org/x");
        assert_eq!(split_target("a.md#b"), ("a.md", Some("b")));
        assert_eq!(split_target("a.md"), ("a.md", None));
    }
}
