//! The page of one thing, `site/shelf/<id>/index.html`, and the page that stays when a thing was
//! taken down. All of it is plain HTML: the film has the browser's own controls, starts only when
//! they are pressed and needs no script. It never starts by itself, so it also suits who asked for
//! less motion and who must not look at something that flashes.

use super::page::{addresses, file_size, kind, Frame, FLASH_ICON};
use super::thing::{Listed, Removed, Thing, CLIP, LICENCES, NEEDS, POSTER, USES};
use crate::site_docs::markdown::escape;
use crate::site_docs::{ADDRESS, REPOSITORY};
use std::fmt::Write as _;

/// The most things under "More like this": what fits beside each other on a laptop.
const MORE: usize = 3;

/// The whole address of a thing's page. It has no version in it, so it never changes.
pub fn address(id: &str) -> String {
    format!("{ADDRESS}shelf/{id}/")
}

/// The frame of a page in a folder of its own.
fn frame(id: &str, name: &str, line: &str, picture: &str, main: &str) -> String {
    Frame {
        title: &format!("{name} - the Shelf"),
        description: line,
        share: [name, line, picture],
        address: &address(id),
        up: "../../",
        shelf: "href=\"../\"",
        script: "",
        main,
    }
    .page()
}

/// The page of `listed`. `all` is everything on the Shelf, for what is like it.
pub fn page(listed: &Listed, all: &[Listed]) -> String {
    let thing = &listed.thing;
    let mut main = String::from("    <article class=\"thing\">\n");
    main += &film(thing);
    main += &heading(listed);
    main += &steps(listed);
    main += &about(thing);
    main += &version_and_licence(listed);
    main += &more(listed, all);
    main += &makers(listed);
    main += "    </article>\n";
    frame(
        &listed.id,
        &escape(&thing.name),
        &escape(&thing.line),
        &format!("{}{POSTER}", address(&listed.id)),
        &main,
    )
}

/// The page that stays at the address of a thing that was taken down.
pub fn removed(gone: &Removed) -> String {
    let (name, why) = (escape(&gone.name), escape(&gone.why));
    let line = format!("{name} was taken off the Shelf.");
    let main = format!(
        r#"    <article class="thing">
      <h1>{name}</h1>
      <p class="thing-line">This is not on the Shelf any more.</p>
      <p>Removed on {}: {why}</p>
      <p><a href="../">See what is on the Shelf</a></p>
    </article>
"#,
        gone.on
    );
    let picture = format!("{ADDRESS}images/editor.png");
    frame(&gone.id, &name, &line, &picture, &main)
}

/// The warning, then the film or the still.
fn film(thing: &Thing) -> String {
    let mut out = String::new();
    let alt = escape(&thing.alt);
    if thing.flashes {
        let film = if thing.still {
            ""
        } else {
            " So does the film below. It starts only when you press play."
        };
        let _ = writeln!(
            out,
            r#"      <p class="thing-flash">{FLASH_ICON}<span><strong>Warning: this one flashes.</strong>{film}</span></p>"#
        );
    }
    if thing.still {
        let _ = writeln!(
            out,
            r#"      <img class="thing-film" src="{POSTER}" width="1280" height="720" alt="{alt}">"#
        );
    } else {
        let _ = writeln!(
            out,
            r#"      <video class="thing-film" src="{CLIP}" poster="{POSTER}" width="1280" height="720" controls muted loop playsinline preload="none" aria-label="Film without sound: {alt}"></video>"#
        );
    }
    out
}

/// What it is called, who made it, what was checked, and the one way to get it.
fn heading(listed: &Listed) -> String {
    let thing = &listed.thing;
    let [file, ..] = addresses(listed);
    // Only what `cargo xtask shelf` looks at before it makes this page (`thing::read`).
    let checked = if thing.kind == "show" {
        "the file is the one listed here, and lumap can open it."
    } else {
        "the file is the one listed here. What is inside it was not checked."
    };
    format!(
        r#"      <h1>{}</h1>
      <p class="thing-maker"><span class="thing-kind">{}</span> Made by {}</p>
      <p class="thing-checked"><strong>Checked:</strong> {checked} What it needs, what it uses and whether it flashes is what its maker says.</p>
      <p><a class="button button-primary" href="{file}">Download the file, {}</a></p>
"#,
        escape(&thing.name),
        kind(listed),
        escape(&thing.made_by),
        file_size(listed.size),
    )
}

/// Three steps for somebody who has never done it. Only a show can be opened in lumap today; the
/// last step of every other kind changes when the Add card is there
/// (todo/shelf-get-it-from-the-site-and-from-lumap.md).
fn steps(listed: &Listed) -> String {
    let last = if listed.thing.kind == "show" {
        format!(
            "<strong>Open it.</strong> In lumap, choose Menu, then Open…, and pick <code>{}</code>.",
            listed.asset()
        )
    } else {
        "<strong>Keep it.</strong> lumap cannot add this kind of thing from a file yet.".to_string()
    };
    format!(
        r#"      <h2>How to get it on your wall</h2>
      <ol class="thing-steps">
        <li><strong>Get lumap.</strong> It is free and runs on Windows. You need version {} or newer. <a href="../../index.html#install">Download lumap</a></li>
        <li><strong>Download the file.</strong> Press the button above. Your browser says where it put it, most often in Downloads.</li>
        <li>{last}</li>
      </ol>
"#,
        listed.thing.needs_lumap
    )
}

/// `items` as a list under `heading`; nothing when there are none. The items are HTML.
fn list(heading: &str, items: &[String]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let mut out = format!("      <h2>{heading}</h2>\n      <ul>\n");
    for item in items {
        let _ = writeln!(out, "        <li>{item}</li>");
    }
    out + "      </ul>\n"
}

/// What it is, needs, does, uses and lets a person change.
fn about(thing: &Thing) -> String {
    let mut out = format!(
        "      <h2>What it is</h2>\n      <p class=\"thing-line\">{}</p>\n      <p>{}</p>\n",
        escape(&thing.line),
        escape(&thing.about),
    );
    let mut needs = vec!["<strong>A projector.</strong>".to_string()];
    for (key, words) in NEEDS {
        if let Some(without) = thing
            .without
            .get(*key)
            .filter(|_| thing.needs.iter().any(|need| need == key))
        {
            needs.push(format!(
                "<strong>{}.</strong> Without it: {}",
                capital(words),
                escape(without)
            ));
        }
    }
    needs.push(format!(
        "<strong>lumap {} or newer.</strong> An older one may not open it.",
        thing.needs_lumap
    ));
    out += &list("You need", &needs);
    let lines = |of: &[String]| of.iter().map(|line| escape(line)).collect::<Vec<_>>();
    out += &list("What it does with them", &lines(&thing.does));
    let mut uses: Vec<String> = USES
        .iter()
        .filter(|(key, _)| thing.uses.iter().any(|used| used == key))
        .map(|(_, words)| (*words).to_string())
        .collect();
    if uses.is_empty() {
        uses.push("Nothing: not the camera, the microphone, the time or the network".to_string());
    }
    out += &list("What it may use", &uses);
    out += "      <h2>How heavy it is</h2>\n";
    out += if thing.heavy {
        "      <p>Heavy: on a slow computer it runs smaller.</p>\n"
    } else {
        "      <p>Light.</p>\n"
    };
    out + &list("What you can change", &lines(&thing.settings))
}

/// `a camera` as the start of a line. The words are the Shelf's own.
fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + letters.as_str()
    })
}

fn version_and_licence(listed: &Listed) -> String {
    let thing = &listed.thing;
    let mut out = format!(
        "      <h2>Version {}</h2>\n      <p>On the Shelf since {}.",
        thing.version, thing.added
    );
    if !thing.changed.is_empty() {
        let _ = write!(out, " New in this version: {}", escape(&thing.changed));
    }
    out += "</p>\n";
    if let Some((key, words, text)) = LICENCES.iter().find(|(key, ..)| *key == thing.licence) {
        let _ = write!(
            out,
            "      <h2>Licence</h2>\n      <p>{words}. <a href=\"{text}\">Read the full licence, {key}</a></p>\n"
        );
    }
    // Only the id and the number go in the address: neither needs escaping there.
    let _ = write!(
        out,
        "      <p><a href=\"{REPOSITORY}/issues/new?title=The%20Shelf%3A%20{}%20version%20{}&amp;body=What%20is%20wrong%3F\">Something wrong with this?</a> It opens a form on GitHub, which needs a free account.</p>\n",
        listed.id, thing.version
    );
    out
}

/// Up to [`MORE`] others: of the same kind first, then those that need something it needs.
fn more(listed: &Listed, all: &[Listed]) -> String {
    let same_kind = |other: &Listed| other.thing.kind == listed.thing.kind;
    let mut like: Vec<&Listed> = all
        .iter()
        .filter(|other| other.id != listed.id)
        .filter(|other| {
            let mut needs = other.thing.needs.iter();
            same_kind(other) || needs.any(|need| listed.thing.needs.contains(need))
        })
        .collect();
    // Stable, so each half stays newest first.
    like.sort_by_key(|other| !same_kind(other));
    let items: Vec<String> = like
        .iter()
        .take(MORE)
        .map(|other| {
            format!(
                "<a href=\"../{}/\">{}</a> {}",
                other.id,
                escape(&other.thing.name),
                escape(&other.thing.line)
            )
        })
        .collect();
    list("More like this", &items)
}

/// The folded part for who makes things.
fn makers(listed: &Listed) -> String {
    let thing = &listed.thing;
    let reads = if thing.needs.is_empty() {
        "It reads nothing from the room.".to_string()
    } else {
        format!("It reads: {}.", thing.needs.join(", "))
    };
    let remix = if thing.remix {
        format!(
            "<a href=\"{REPOSITORY}/tree/main/shelf/{}\">Open its folder</a>. To make your own from it, copy the folder under a new name, change the file, and follow <a href=\"../../docs/developers/shelf.html\">the guide for makers</a>.",
            listed.id
        )
    } else {
        "Its maker has not offered it for remixing.".to_string()
    };
    format!(
        r#"      <details class="thing-makers">
        <summary>For makers</summary>
        <p>The file is <code>{}</code>, {} bytes. Its SHA-256 is <code>{}</code>.</p>
        <p>{reads}</p>
        <p>{remix}</p>
      </details>
"#,
        listed.asset(),
        listed.size,
        thing.sha256,
    )
}
