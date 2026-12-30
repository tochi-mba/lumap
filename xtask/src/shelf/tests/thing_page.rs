//! The page of one thing, made from `thing.toml` by the command itself.

use super::*;

/// `parts` stand in `page` in this order.
fn in_order(page: &str, parts: &[&str]) {
    let mut from = 0;
    for part in parts {
        let at = page[from..].find(part);
        assert!(at.is_some(), "{part} is not there, or too early, in {page}");
        from += at.unwrap() + part.len();
    }
}

/// The value of every `name="…"` in `page`.
fn values<'a>(page: &'a str, name: &str) -> Vec<&'a str> {
    let start = format!(" {name}=\"");
    page.split(start.as_str())
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap())
        .collect()
}

/// The lanterns alone, with `from` in their `thing.toml` changed to `to`.
fn changed(name: &str, from: &str, to: &str) -> Repo {
    assert!(lanterns().contains(from), "{from}");
    let repo = Repo::new(name);
    let words = lanterns().replace(from, to);
    repo.thing("lanterns", &words, "lanterns.toml", b"lamp");
    repo
}

#[test]
fn a_page_has_everything_in_its_order() {
    let repo = Repo::filled("page-order");
    run(&repo.dir, true).unwrap();
    let sum = sha256_hex(b"lamp");
    in_order(
        &repo.made("lanterns/index.html"),
        &[
            "<title>Paper &lt;lanterns&gt; - the Shelf - lumap",
            "<video ",
            "<h1>Paper &lt;lanterns&gt;</h1>",
            "Room effect</span> Made by lumap",
            "<strong>Checked:</strong> the file is the one listed here. What is inside it was not checked.",
            "href=\"https://github.com/tochi-mba/lumap/releases/download/shelf/lanterns-2.toml\">Download the file, 1 KB</a>",
            "<strong>Get lumap.</strong>",
            "version 0.9.10 or newer",
            "<strong>Download the file.</strong>",
            "<strong>Keep it.</strong>",
            "<h2>What it is</h2>",
            "drift up the wall &amp; gather",
            "Paper lanterns rise slowly.",
            "<h2>You need</h2>",
            "A projector.",
            "<strong>A camera.</strong> Without it: They do not see you.",
            "<strong>Lamps.</strong> Without it: They drift by themselves.",
            "lumap 0.9.10 or newer.",
            "<h2>What it does with them</h2>",
            "Gathers round a lamp",
            "<h2>What it may use</h2>",
            "<li>The camera</li>",
            "<h2>How heavy it is</h2>",
            "Light.",
            "<h2>What you can change</h2>",
            "<li>How many</li>",
            "<h2>Version 2</h2>",
            "New in this version: They rise more slowly.",
            "<h2>Licence</h2>",
            "Anyone may use and change it. <a href=\"https://creativecommons.org/publicdomain/zero/1.0/\">",
            "issues/new?title=The%20Shelf%3A%20lanterns%20version%202&amp;body=",
            "Something wrong with this?</a>",
            "<summary>For makers</summary>",
            "<code>lanterns-2.toml</code>, 4 bytes",
            sum.as_str(),
            "It reads: lamps, camera.",
            "not offered it for remixing",
        ],
    );
    in_order(
        &repo.made("party/index.html"),
        &[
            "and lumap can open it.",
            "<strong>Open it.</strong> In lumap, choose Menu, then Open…, and pick <code>party-1.lumap.toml</code>",
            "Nothing: not the camera",
            "Heavy: on a slow computer",
            "tree/main/shelf/party\">Open its folder</a>",
        ],
    );
}

#[test]
fn a_part_with_nothing_to_say_is_left_out() {
    let repo = Repo::filled("page-parts");
    run(&repo.dir, true).unwrap();
    let party = repo.made("party/index.html");
    for part in [
        "What it does with them",
        "What you can change",
        "New in this version",
        "Without it",
        "More like this",
        "{{",
    ] {
        assert!(!party.contains(part), "{part} is in {party}");
    }
}

#[test]
fn a_film_waits_for_a_press_and_a_warning_stands_before_it() {
    let repo = Repo::filled("page-film");
    run(&repo.dir, true).unwrap();
    let party = repo.made("party/index.html");
    in_order(
        &party,
        &[
            "class=\"thing-flash\"><svg ",
            "aria-hidden=\"true\"",
            "Warning: this one flashes.",
            "starts only when you press play",
            "<video class=\"thing-film\" src=\"clip.mp4\" poster=\"poster.jpg\"",
            " controls muted loop playsinline preload=\"none\" aria-label=\"Film without sound: Two doors in colour\"",
        ],
    );
    let lanterns = repo.made("lanterns/index.html");
    assert!(!lanterns.contains("flashes.</strong>"), "{lanterns}");
    for page in [party, lanterns] {
        assert!(!page.contains("autoplay"), "{page}");
        // The inline no-js toggle and the site's own script, and no other: nothing on the page can start a film.
        assert_eq!(page.matches("<script").count(), 2, "{page}");
        assert!(
            page.contains(
                r#"<script>document.documentElement.classList.replace("no-js","js");</script>"#
            ),
            "{page}"
        );
        assert!(page.contains("src=\"../../app.js\""), "{page}");
    }
}

#[test]
fn a_thing_that_does_not_move_has_a_still_and_no_player() {
    let repo = changed(
        "page-still",
        "flashes = false",
        "flashes = true\nstill = true",
    );
    let wrong = repo.wrong();
    assert!(wrong.contains("clip.mp4 is there"), "{wrong}");
    std::fs::remove_file(repo.dir.join("shelf/lanterns/clip.mp4")).unwrap();
    run(&repo.dir, true).unwrap();
    run(&repo.dir, false).unwrap();
    let page = repo.made("lanterns/index.html");
    let still = "<img class=\"thing-film\" src=\"poster.jpg\" width=\"1280\" height=\"720\" alt=\"Paper lanterns over a dark wall\">";
    in_order(
        &page,
        &["Warning: this one flashes.</strong></span>", still],
    );
    assert!(
        !page.contains("<video") && !page.contains("clip.mp4"),
        "{page}"
    );
    assert!(!repo.made("index.html").contains("shelf-play"));
    assert!(!repo.dir.join("site/shelf/lanterns/clip.mp4").exists());
    let index: serde_json::Value = serde_json::from_str(&repo.made("index.json")).unwrap();
    assert!(index["things"][0].get("clip").is_none(), "{index}");
}

#[test]
fn a_link_in_a_chat_shows_the_thing() {
    let repo = Repo::filled("page-share");
    run(&repo.dir, true).unwrap();
    let page = repo.made("lanterns/index.html");
    let address = "https://tochi-mba.github.io/lumap/shelf/lanterns/";
    for part in [
        "property=\"og:title\" content=\"Paper &lt;lanterns&gt;\"".to_string(),
        "property=\"og:description\" content=\"Lanterns drift up the wall &amp; gather round a lamp.\""
            .to_string(),
        format!("property=\"og:image\" content=\"{address}poster.jpg\""),
        format!("property=\"og:url\" content=\"{address}\""),
        format!("rel=\"canonical\" href=\"{address}\""),
    ] {
        assert!(page.contains(&part), "{part} is not in {page}");
    }
}

/// Everything a maker types, with all that could make it more than text.
#[test]
fn what_a_maker_typed_is_only_ever_text() {
    let bad = "\\\"><script>x</script>{{main}}&'";
    let link = "<a href='javascript:x'>http";
    let repo = Repo::new("page-hostile");
    let words = lanterns()
        .replace("Paper <lanterns>", "../../<b>{{up}}\\\"")
        .replace("Lanterns drift up the wall & gather round a lamp.", bad)
        .replace("Paper lanterns rise slowly. They like the light.", link)
        .replace("Paper lanterns over a dark wall", bad)
        .replace("They drift by themselves.", bad)
        .replace("They do not see you.", link)
        .replace("Gathers round a lamp", bad)
        .replace("How many", link)
        .replace("They rise more slowly.", bad)
        .replace("made_by = \"lumap\"", &format!("made_by = \"{bad}\""))
        + &format!("words = [\"{bad}\"]\n");
    repo.thing("lanterns", &words, "lanterns.toml", b"lamp");
    let other = lanterns();
    repo.thing("other", &other, "lanterns.toml", b"lamp");
    run(&repo.dir, true).unwrap();
    // The other's page names the first under "More like this".
    let other = repo.made("other/index.html");
    assert!(other.contains(
        "<a href=\"../lanterns/\">../../&lt;b&gt;{{up}}&quot;</a> &quot;&gt;&lt;script&gt;"
    ));
    for (page, scripts) in [
        (repo.made("lanterns/index.html"), 2),
        (other, 2),
        (repo.made("index.html"), 3),
    ] {
        assert_eq!(page.matches("<script").count(), scripts, "{page}");
        assert!(
            page.contains(
                r#"<script>document.documentElement.classList.replace("no-js","js");</script>"#
            ),
            "{page}"
        );
        assert!(
            !page.contains("<b>") && !page.contains("<a href='"),
            "{page}"
        );
        assert_eq!(page.matches("<main").count(), 1, "{page}");
        // An address is one of ours or of a licence, never something a maker typed.
        for address in ["href", "src", "poster", "data-clip"]
            .iter()
            .flat_map(|name| values(&page, name))
        {
            let ours = address.starts_with("https://github.com/tochi-mba/lumap")
                || address.starts_with("https://tochi-mba.github.io/lumap/")
                || address.starts_with("https://creativecommons.org/")
                || !address.contains(':');
            assert!(ours && !address.contains("&lt;"), "{address}");
        }
    }
    // The same words in index.json come back as they were typed.
    let index: serde_json::Value = serde_json::from_str(&repo.made("index.json")).unwrap();
    let typed = index["things"][0]["line"].as_str();
    assert_eq!(typed, Some("\"><script>x</script>{{main}}&'"));
    // A name that looks like a path is a name: every file is where its folder says.
    let mut made = files(&repo.dir.join("site")).unwrap();
    made.sort();
    let expected = [
        "shelf/index.html",
        "shelf/index.json",
        "shelf/lanterns/clip.mp4",
        "shelf/lanterns/index.html",
        "shelf/lanterns/poster.jpg",
        "shelf/other/clip.mp4",
        "shelf/other/index.html",
        "shelf/other/poster.jpg",
        "shelf/sitemap.xml",
    ];
    assert_eq!(made, expected);
}

#[test]
fn a_folder_that_is_no_plain_name_is_refused() {
    for id in ["..up", "a.b", "Lanterns", "a b"] {
        let repo = Repo::new("page-id");
        repo.thing(id, &lanterns(), "lanterns.toml", b"lamp");
        assert!(run(&repo.dir, true).is_err(), "{id}");
        assert!(!repo.dir.join("site").exists(), "{id}");
    }
}

#[test]
fn what_only_the_page_says_is_checked_too() {
    let long = "long ".repeat(81);
    for (from, to, why) in [
        (
            "Paper lanterns rise slowly. They like the light.",
            long.as_str(),
            "about is longer than 400",
        ),
        (
            "uses = [\"camera\"]",
            "uses = [\"camera\", \"network\"]",
            "uses \"network\" is not one of camera, microphone, time",
        ),
        (
            "uses = [\"camera\"]",
            "uses = []",
            "needs the camera, and uses does not say so",
        ),
        (
            "lamps = \"They drift by themselves.\", ",
            "",
            "without does not say what happens without lamps",
        ),
        (
            "{ lamps",
            "{ music = \"It is quiet.\", lamps",
            "without \"music\" is not in needs",
        ),
        (
            "They do not see you.",
            " ",
            "without.camera is not one line",
        ),
        (
            "changed = \"They rise more slowly.\"\n",
            "",
            "changed is not one line",
        ),
        ("Gathers round a lamp", "", "does is not one line"),
        ("How many", "a\\tb", "settings is not one line"),
        ("Paper <lanterns>", "a\\rb", "name is not one line"),
    ] {
        let wrong = changed("page-words", from, to).wrong();
        assert!(wrong.contains(why), "{why} is not in {wrong}");
    }
}

#[test]
fn the_check_fails_on_a_things_page_that_is_old_or_gone() {
    let repo = Repo::filled("page-stale");
    run(&repo.dir, true).unwrap();
    run(&repo.dir, false).unwrap();
    repo.write("site/shelf/party/index.html", b"old");
    std::fs::remove_file(repo.dir.join("site/shelf/lanterns/index.html")).unwrap();
    let why = run(&repo.dir, false).unwrap_err().to_string();
    assert!(why.contains("party/index.html"), "{why}");
    assert!(why.contains("lanterns/index.html"), "{why}");
}

#[test]
fn the_sitemap_has_every_page() {
    let repo = Repo::filled("page-map");
    run(&repo.dir, true).unwrap();
    let map = repo.made("sitemap.xml");
    in_order(
        &map,
        &[
            "<loc>https://tochi-mba.github.io/lumap/shelf/</loc>",
            "<loc>https://tochi-mba.github.io/lumap/shelf/party/</loc>",
            "<loc>https://tochi-mba.github.io/lumap/shelf/lanterns/</loc>",
            "</urlset>",
        ],
    );
    assert_eq!(map.matches("<loc>").count(), 3, "{map}");
}

#[test]
fn more_like_this_is_the_same_kind_first_and_then_the_same_needs() {
    let repo = Repo::filled("page-more");
    let tool = lanterns()
        .replace("room-effect", "tool")
        .replace("Paper <lanterns>", "Level")
        .replace("2026-12-20", "2026-12-21");
    repo.thing("level", &tool, "lanterns.toml", b"lamp");
    repo.thing("moths", &lanterns(), "lanterns.toml", b"lamp");
    run(&repo.dir, true).unwrap();
    let page = repo.made("lanterns/index.html");
    in_order(
        &page,
        &[
            "More like this",
            "href=\"../moths/\"",
            "href=\"../level/\">Level</a>",
        ],
    );
    // The party is of another kind and needs nothing; and nothing is like itself.
    assert!(!page.contains("../party/") && !page.contains("../lanterns/"));
}

#[test]
fn a_thing_that_was_taken_down_leaves_a_page_that_says_why() {
    let repo = Repo::filled("page-removed");
    let words = b"name = \"Paper <lanterns>\"\nremoved = \"2026-12-22\"\nwhy = \"It flashed & it did not say so.\"\n";
    repo.write("shelf/lanterns/thing.toml", words);
    run(&repo.dir, true).unwrap();
    run(&repo.dir, false).unwrap();
    let page = repo.made("lanterns/index.html");
    in_order(
        &page,
        &[
            "<h1>Paper &lt;lanterns&gt;</h1>",
            "Removed on 2026-12-22: It flashed &amp; it did not say so.",
        ],
    );
    assert!(!page.contains("releases/download/shelf"), "{page}");
    assert!(!repo.dir.join("site/shelf/lanterns/clip.mp4").exists());
    assert!(!repo.made("index.html").contains("lanterns/"));
    assert!(!repo.made("index.json").contains("lanterns"));
    assert!(repo.made("sitemap.xml").contains("/shelf/lanterns/</loc>"));

    repo.write(
        "shelf/lanterns/thing.toml",
        b"name = \"Paper\"\nremoved = \"yesterday\"\nwhy = \"\"\n",
    );
    let wrong = repo.wrong();
    assert!(
        wrong.contains("removed \"yesterday\" is not a date"),
        "{wrong}"
    );
    assert!(wrong.contains("why is not one line"), "{wrong}");
    repo.write("shelf/lanterns/thing.toml", b"removed = \"2026-12-22\"\n");
    assert!(repo.wrong().contains("missing field `name`"));
}

/// The two samples of the guide for makers, as they stand there, on the Shelf of today's lumap.
#[test]
fn the_guides_samples_are_accepted() {
    let guide = include_str!("../../../../docs/developers/shelf.md");
    let samples: Vec<&str> = guide
        .split("```toml\n")
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap())
        .collect();
    let [listed, removed] = samples[..] else {
        panic!("the guide has {} samples", samples.len());
    };
    let sum = "<the SHA-256 of that file, 64 letters and digits>";
    assert!(listed.contains(sum), "{listed}");
    let listed = listed.replace(sum, &sha256_hex(b"lamp"));
    let repo = Repo::new("guide");
    let cargo = include_str!("../../../../Cargo.toml");
    repo.write("Cargo.toml", cargo.as_bytes());
    repo.thing("lanterns", &listed, "paper-lanterns.toml", b"lamp");
    run(&repo.dir, true).unwrap();
    assert!(repo.made("index.json").contains("Paper lanterns"));
    repo.write("shelf/lanterns/thing.toml", removed.as_bytes());
    run(&repo.dir, true).unwrap();
    assert!(repo.made("lanterns/index.html").contains("Removed on "));
}
