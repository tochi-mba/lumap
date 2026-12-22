//! The Shelf's page: a card for each thing. Every card is there without scripts;
//! `site/shelf.js` adds the filters, the search and the films. `page.html` is the frame round
//! it, which every page of the Shelf has.

use super::thing::{Listed, CLIP, KINDS, LICENCES, NEEDS, POSTER};
use crate::site_docs::markdown::escape;
use crate::site_docs::{ADDRESS, REPOSITORY};
use std::fmt::Write as _;

/// The triangle beside the words of every flash warning, in the colour of the text it stands in: a
/// warning is never said by colour (D8 in todo/owner-decisions-2026-12-22.md).
pub const FLASH_ICON: &str = r#"<svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><path d="M12 3 2 21h20z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/><path d="M12 9v6M12 17v2" stroke="currentColor" stroke-width="2"/></svg>"#;

/// Where the files are: one release that holds every thing's file.
fn download(thing: &Listed) -> String {
    format!("{REPOSITORY}/releases/download/shelf/{}", thing.asset())
}

/// What a page of the Shelf has of its own. All of it is HTML already: a thing's own words are
/// escaped by who puts them here.
pub struct Frame<'a> {
    /// Its name in the browser's tab, before "lumap".
    pub title: &'a str,
    /// What a search engine shows of it.
    pub description: &'a str,
    /// The name, the line and the picture a link to it shows in a chat.
    pub share: [&'a str; 3],
    /// Its whole address.
    pub address: &'a str,
    /// The way from it to the site's own folder.
    pub up: &'a str,
    /// The attributes of the menu's link to the Shelf.
    pub shelf: &'a str,
    /// The script it needs beside the site's own.
    pub script: &'a str,
    /// What is on it.
    pub main: &'a str,
}

impl Frame<'_> {
    /// The whole page.
    pub fn page(&self) -> String {
        let [share_title, share_line, picture] = self.share;
        fill(
            include_str!("page.html"),
            &[
                ("title", self.title),
                ("description", self.description),
                ("share_title", share_title),
                ("share_line", share_line),
                ("picture", picture),
                ("address", self.address),
                ("up", self.up),
                ("shelf", self.shelf),
                ("script", self.script),
                ("repository", REPOSITORY),
                ("main", self.main),
            ],
        )
    }
}

/// `template` with each `{{key}}` as `words` have it. What is put in is never looked through
/// again, so nothing in a thing's own words is taken for a place to fill in.
fn fill(template: &str, words: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once("{{") {
        out.push_str(before);
        let (key, tail) = after.split_once("}}").unwrap_or((after, ""));
        match words.iter().find(|(k, _)| *k == key) {
            Some((_, word)) => out.push_str(word),
            // Left to be seen: a test looks for it.
            None => {
                let _ = write!(out, "{{{{{key}}}}}");
            }
        }
        rest = tail;
    }
    out + rest
}

/// The addresses of a thing's file, still and film. The last two are from the Shelf's page.
pub fn addresses(thing: &Listed) -> [String; 3] {
    [
        download(thing),
        format!("{}/{POSTER}", thing.id),
        format!("{}/{CLIP}", thing.id),
    ]
}

/// The whole page.
pub fn page(things: &[Listed]) -> String {
    let main = if things.is_empty() {
        include_str!("empty.html").to_string()
    } else {
        tools(things) + &grid(things)
    };
    let hero = fill(include_str!("list.html"), &[("repository", REPOSITORY)]);
    Frame {
        title: "The Shelf",
        description: "More for your wall, free: things people can add to lumap, the projection mapping app for Windows.",
        share: [
            "The Shelf: more for your wall",
            "Things to add to your lumap. Free, and no account.",
            &format!("{ADDRESS}images/editor.png"),
        ],
        address: &format!("{ADDRESS}shelf/"),
        up: "../",
        shelf: "href=\"index.html\" aria-current=\"page\"",
        script: "  <script type=\"module\" src=\"../shelf.js\"></script>\n",
        main: &(hero + &main),
    }
    .page()
}

/// What one of its kind is called.
pub fn kind(listed: &Listed) -> &'static str {
    KINDS
        .iter()
        .find(|(key, ..)| *key == listed.thing.kind)
        .map_or("", |(_, one, _)| *one)
}

/// The search, the chips and the order. Hidden until the script that works them is there.
fn tools(things: &[Listed]) -> String {
    let mut out = String::from(
        r#"    <section id="shelf-tools" class="shelf-tools" aria-label="Find something" hidden>
      <div class="shelf-find">
        <label for="shelf-search">Search the Shelf</label>
        <input id="shelf-search" type="search" autocomplete="off" spellcheck="false" placeholder="Type a word, such as lamp">
      </div>
      <div class="shelf-find">
        <label for="shelf-sort">Order</label>
        <select id="shelf-sort"><option value="new">New</option><option value="picked">Picked by us</option></select>
      </div>
      <div class="shelf-chips" role="group" aria-label="Kind">
        <button class="shelf-chip" type="button" data-kind="" aria-pressed="true">Everything</button>
"#,
    );
    for (key, _, many) in KINDS {
        if things.iter().any(|t| t.thing.kind == *key) {
            let _ = writeln!(
                out,
                "        <button class=\"shelf-chip\" type=\"button\" data-kind=\"{key}\" aria-pressed=\"false\">{many}</button>"
            );
        }
    }
    out.push_str("      </div>\n");
    let needed: Vec<_> = NEEDS
        .iter()
        .filter(|(key, _)| {
            things
                .iter()
                .any(|t| t.thing.needs.iter().any(|n| n == key))
        })
        .collect();
    if !needed.is_empty() {
        out.push_str(
            "      <div class=\"shelf-chips\" role=\"group\" aria-label=\"What you do not have\">\n",
        );
        for (key, words) in needed {
            let _ = writeln!(
                out,
                "        <button class=\"shelf-chip\" type=\"button\" data-without=\"{key}\" aria-pressed=\"false\">Works without {words}</button>"
            );
        }
        out.push_str("      </div>\n");
    }
    out.push_str(
        r#"      <p id="shelf-status" aria-live="polite"></p>
    </section>
"#,
    );
    out
}

fn grid(things: &[Listed]) -> String {
    let mut out = String::from("    <ul id=\"shelf-things\" class=\"shelf-grid\">\n");
    for thing in things {
        out.push_str(&card(thing));
    }
    out.push_str(
        r#"    </ul>
    <div id="shelf-none" class="shelf-empty" hidden>
      <p id="shelf-none-words"></p>
      <button id="shelf-clear" class="button button-secondary" type="button">Show everything</button>
    </div>
"#,
    );
    out
}

/// One card, on one line: a page of source is at most 1000 lines, and a change to a thing is a
/// change to one of them.
fn card(listed: &Listed) -> String {
    let thing = &listed.thing;
    let [_, poster, clip] = addresses(listed);
    let name = escape(&thing.name);
    let kind = kind(listed);
    let mut out = format!(
        "      <li class=\"shelf-card\" data-kind=\"{}\" data-needs=\"{}\" data-words=\"{}\"",
        thing.kind,
        thing.needs.join(" "),
        escape(&search_words(listed, kind)),
    );
    if thing.picked {
        out.push_str(" data-picked=\"yes\"");
    }
    if thing.flashes {
        out.push_str(" data-flashes=\"yes\"");
    }
    let _ = write!(
        out,
        "><div class=\"shelf-picture\"><img src=\"{poster}\" width=\"1280\" height=\"720\" alt=\"{}\" loading=\"lazy\">",
        escape(&thing.alt),
    );
    if !thing.still {
        let _ = write!(
            out,
            "<button class=\"shelf-play\" type=\"button\" data-clip=\"{clip}\" aria-label=\"Play the film of {name}\" hidden>Play</button>"
        );
    }
    let _ = write!(
        out,
        "</div><div class=\"shelf-words\"><p class=\"shelf-kind\">{kind}</p><h2><a href=\"{}/\">{name}</a></h2><p>{}</p><ul class=\"shelf-marks\">",
        listed.id,
        escape(&thing.line),
    );
    for mark in marks(listed) {
        let _ = write!(out, "<li>{mark}</li>");
    }
    if thing.flashes {
        let _ = write!(
            out,
            "<li class=\"shelf-flashes\">{FLASH_ICON}This one flashes</li>"
        );
    }
    let _ = write!(
        out,
        "</ul><p class=\"shelf-maker\">Made by {}. Version {}.",
        escape(&thing.made_by),
        thing.version
    );
    if let Some((_, words, text)) = LICENCES.iter().find(|(key, ..)| *key == thing.licence) {
        let _ = write!(out, " <a href=\"{text}\">{words}</a>.");
    }
    if thing.remix {
        let _ = write!(
            out,
            " <a href=\"{REPOSITORY}/tree/main/shelf/{}\">How this was made</a>.",
            listed.id
        );
    }
    out.push_str("</p></div></li>\n");
    out
}

/// What a card says beside its line, in words.
fn marks(listed: &Listed) -> Vec<String> {
    let thing = &listed.thing;
    let mut out: Vec<String> = NEEDS
        .iter()
        .filter(|(key, _)| thing.needs.iter().any(|n| n == key))
        .map(|(_, words)| format!("Needs {words}"))
        .collect();
    if out.is_empty() {
        out.push("Works with only a projector".to_string());
    }
    if thing.heavy {
        out.push("Heavy: a slow computer runs it smaller".to_string());
    }
    out.push(format!("{} to download", file_size(listed.size)));
    out
}

/// What the search looks in.
fn search_words(listed: &Listed, kind: &str) -> String {
    let thing = &listed.thing;
    let mut words = vec![
        thing.name.as_str(),
        kind,
        thing.line.as_str(),
        thing.made_by.as_str(),
    ];
    words.extend(thing.needs.iter().map(String::as_str));
    words.extend(thing.words.iter().map(String::as_str));
    words.join(" ").to_lowercase()
}

/// `41 KB` or `2.5 MB`, never less than it is.
pub fn file_size(bytes: usize) -> String {
    const MB: usize = 1024 * 1024;
    if bytes < MB {
        return format!("{} KB", bytes.div_ceil(1024));
    }
    let tenths = (bytes * 10).div_ceil(MB);
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

#[cfg(test)]
#[test]
fn a_size_is_never_less_than_it_is() {
    assert_eq!(file_size(1), "1 KB");
    assert_eq!(file_size(41 * 1024), "41 KB");
    assert_eq!(file_size(2 * 1024 * 1024 + 1), "2.1 MB");
}

#[cfg(test)]
#[test]
fn what_is_put_in_a_page_is_not_filled_in_itself() {
    let words = [("a", "{{b}} {{"), ("b", "no")];
    assert_eq!(
        fill("1 {{a}} 2 {{b}} {{c}}", &words),
        "1 {{b}} {{ 2 no {{c}}"
    );
}
