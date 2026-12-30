use super::*;
use std::path::PathBuf;

mod thing_page;

/// The first bytes of a JPEG of 1280 by 720: all that is read of one.
const JPEG: &[u8] = b"\xff\xd8\xff\xc0\x00\x11\x08\x02\xd0\x05\x00";
/// The first bytes of an MP4 with one track of pictures.
const MP4: &[u8] = b"\x00\x00\x00\x18ftypisom....hdlr\0\0\0\0\0\0\0\0vide";
const SHOW: &str = include_str!("../../../examples/two-projector-demo.lumap.toml");

/// `thing.toml` of a room effect whose file holds `lamp`.
fn lanterns() -> String {
    format!(
        r#"name = "Paper <lanterns>"
kind = "room-effect"
line = "Lanterns drift up the wall & gather round a lamp."
about = "Paper lanterns rise slowly. They like the light."
alt = "Paper lanterns over a dark wall"
needs = ["lamps", "camera"]
without = {{ lamps = "They drift by themselves.", camera = "They do not see you." }}
uses = ["camera"]
does = ["Gathers round a lamp"]
settings = ["Colour", "How many"]
heavy = false
flashes = false
made_by = "lumap"
licence = "CC0-1.0"
version = 2
changed = "They rise more slowly."
needs_lumap = "0.9.10"
added = "2026-12-20"
file = "lanterns.toml"
sha256 = "{}"
"#,
        sha256::hex(b"lamp")
    )
}

/// `thing.toml` of a show that flashes, with how its film is made.
fn party() -> String {
    format!(
        r#"name = "Party"
kind = "show"
line = "A whole evening."
about = "Six scenes, one after another."
alt = "Two doors in colour"
needs = []
uses = []
heavy = true
flashes = true
made_by = "Somebody"
licence = "CC-BY-4.0"
version = 1
needs_lumap = "0.10.0"
added = "2026-12-22"
file = "party.lumap.toml"
sha256 = "{}"
words = ["disco"]
picked = true
remix = true

[film]
look = "plasma"
seconds = 8
"#,
        sha256::hex(SHOW.as_bytes())
    )
}

/// A repository of lumap 0.10.0 in a folder of its own.
struct Repo(PathBuf);

impl Repo {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("xtask-shelf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let repo = Self(root);
        repo.write("Cargo.toml", b"[workspace.package]\nversion = \"0.10.0\"\n");
        repo
    }

    /// The same with the lanterns and the party on its Shelf.
    fn filled(name: &str) -> Self {
        let repo = Self::new(name);
        repo.thing("lanterns", &lanterns(), "lanterns.toml", b"lamp");
        repo.thing("party", &party(), "party.lumap.toml", SHOW.as_bytes());
        repo
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        let to = self.0.join(path);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, bytes).unwrap();
    }

    fn thing(&self, id: &str, words: &str, file: &str, bytes: &[u8]) {
        self.write(&format!("shelf/{id}/thing.toml"), words.as_bytes());
        self.write(&format!("shelf/{id}/poster.jpg"), JPEG);
        self.write(&format!("shelf/{id}/clip.mp4"), MP4);
        self.write(&format!("shelf/{id}/{file}"), bytes);
    }

    fn made(&self, path: &str) -> String {
        std::fs::read_to_string(self.0.join("site/shelf").join(path)).unwrap()
    }

    /// Why the Shelf cannot be made.
    fn wrong(&self) -> String {
        build(&self.0).unwrap_err().to_string()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_checksum_is_the_published_one() {
    // The examples of FIPS 180-4, and a length that takes the padding into a block of its own.
    assert_eq!(
        sha256::hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256::hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256::hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

#[test]
fn the_shelf_of_this_repository_is_current() {
    run(&crate::root(), false).unwrap();
}

#[test]
fn an_empty_shelf_says_so_and_offers_nothing_to_look_through() {
    let repo = Repo::new("empty");
    run(&repo.0, true).unwrap();
    let page = repo.made("index.html");
    assert!(page.contains("Nothing is on the Shelf yet."), "{page}");
    assert!(!page.contains("shelf-tools"), "{page}");
    assert!(!page.contains("{{"), "{page}");
    let index: serde_json::Value = serde_json::from_str(&repo.made("index.json")).unwrap();
    assert_eq!(index, serde_json::json!({"version": 1, "things": []}));
}

#[test]
fn a_card_says_what_the_thing_is_and_needs_and_links_to_its_page() {
    let repo = Repo::filled("cards");
    run(&repo.0, true).unwrap();
    let page = repo.made("index.html");
    let cards: Vec<&str> = page
        .lines()
        .filter(|l| l.contains("class=\"shelf-card\""))
        .collect();
    assert_eq!(cards.len(), 2, "{page}");
    // Newest first.
    let (party, lanterns) = (cards[0], cards[1]);
    for part in [
        "<h2><a href=\"lanterns/\">Paper &lt;lanterns&gt;</a></h2>",
        "drift up the wall &amp; gather",
        "data-kind=\"room-effect\" data-needs=\"lamps camera\"",
        "<li>Needs a camera</li><li>Needs lamps</li><li>1 KB to download</li>",
        "alt=\"Paper lanterns over a dark wall\"",
        "data-clip=\"lanterns/clip.mp4\"",
        "Made by lumap. Version 2. <a href=\"https://creativecommons.org/publicdomain/zero/1.0/\">",
    ] {
        assert!(lanterns.contains(part), "{part} is not in {lanterns}");
    }
    assert!(!lanterns.contains("flashes") && !lanterns.contains("How this was made"));
    for part in [
        "<h2><a href=\"party/\">Party</a></h2>",
        "</svg>This one flashes</li>",
        "Works with only a projector",
        "Heavy: a slow computer runs it smaller",
        "data-picked=\"yes\" data-flashes=\"yes\"",
        "a whole evening. somebody disco\"",
        "tree/main/shelf/party\">How this was made</a>",
    ] {
        assert!(party.contains(part), "{part} is not in {party}");
    }
    // Only what is there can be asked for.
    assert!(page.contains("data-kind=\"show\" aria-pressed=\"false\">Shows</button>"));
    assert!(!page.contains(">Games</button>"));
    assert!(page.contains(">Works without a camera</button>"));
    assert!(!page.contains(">Works without music</button>"));
}

#[test]
fn the_index_has_what_lumap_needs_to_fetch_and_check_a_file() {
    let repo = Repo::filled("index");
    run(&repo.0, true).unwrap();
    let index: serde_json::Value = serde_json::from_str(&repo.made("index.json")).unwrap();
    assert_eq!(index["version"], 1);
    let party = &index["things"][0];
    assert_eq!(party["id"], "party");
    assert_eq!(party["size"].as_u64(), Some(SHOW.len() as u64));
    assert_eq!(party["sha256"], sha256::hex(SHOW.as_bytes()));
    assert_eq!(party["flashes"], true);
    assert_eq!(
        party["file"],
        "https://github.com/tochi-mba/lumap/releases/download/shelf/party-1.lumap.toml"
    );
    assert_eq!(
        party["page"],
        "https://tochi-mba.github.io/lumap/shelf/party/"
    );
    assert_eq!(
        party["clip"],
        "https://tochi-mba.github.io/lumap/shelf/party/clip.mp4"
    );
}

#[test]
fn the_check_fails_on_a_stale_page_and_on_a_file_nothing_makes() {
    let repo = Repo::filled("stale");
    let why = run(&repo.0, false).unwrap_err().to_string();
    assert!(why.contains("index.html"), "{why}");
    assert!(why.contains("cargo xtask shelf"), "{why}");
    run(&repo.0, true).unwrap();
    run(&repo.0, false).unwrap();
    repo.write("site/shelf/gone/poster.jpg", JPEG);
    repo.write("site/shelf/party/clip.mp4", b"another film");
    let why = run(&repo.0, false).unwrap_err().to_string();
    assert!(why.contains("gone/poster.jpg"), "{why}");
    assert!(why.contains("party/clip.mp4"), "{why}");
    run(&repo.0, true).unwrap();
    run(&repo.0, false).unwrap();
    assert!(!repo.0.join("site/shelf/gone/poster.jpg").exists());
}

#[test]
fn a_thing_that_leaves_something_out_is_not_listed() {
    for (line, field) in [
        ("licence = \"CC0-1.0\"\n", "licence"),
        ("needs = [\"lamps\", \"camera\"]\n", "needs"),
        ("uses = [\"camera\"]\n", "uses"),
        (
            "about = \"Paper lanterns rise slowly. They like the light.\"\n",
            "about",
        ),
        ("flashes = false\n", "flashes"),
        ("heavy = false\n", "heavy"),
    ] {
        let repo = Repo::new(&format!("without-{field}"));
        let words = lanterns().replace(line, "");
        repo.thing("lanterns", &words, "lanterns.toml", b"lamp");
        let wrong = repo.wrong();
        let why = format!("missing field `{field}`");
        assert!(wrong.contains(&why), "{wrong}");
        assert!(wrong.contains("shelf/lanterns/thing.toml: "), "{wrong}");
        // Nothing is written while something is wrong.
        assert!(run(&repo.0, true).is_err());
        assert!(!repo.0.join("site").exists());
    }
}

#[test]
fn every_wrong_word_is_named_at_once() {
    let repo = Repo::new("words");
    let words = lanterns()
        .replace("room-effect", "plugin")
        .replace("\"lamps\"", "\"money\"")
        .replace("CC0-1.0", "All rights reserved")
        .replace("version = 2", "version = 0")
        .replace("0.9.10", "0.11.0")
        .replace("2026-12-20", "today")
        .replace("\"lanterns.toml\"", "\"../lanterns.toml\"")
        .replace("Paper <lanterns>", &"long ".repeat(9))
        + "words = [\"two\\nlines\"]\n";
    repo.thing("Lanterns", &words, "lanterns.toml", b"lamp");
    let wrong = repo.wrong();
    for part in [
        "the folder's name",
        "name is longer than 40",
        "words \"two\\nlines\"",
        "kind \"plugin\"",
        "needs \"money\"",
        "licence \"All rights reserved\"",
        "version starts at 1",
        "needs lumap 0.11.0, and the newest is 0.10.0",
        "added \"today\"",
        "file \"../lanterns.toml\"",
    ] {
        assert!(wrong.contains(part), "{part} is not in {wrong}");
    }
}

#[test]
fn a_key_nobody_reads_is_a_mistake() {
    let repo = Repo::new("key");
    let words = lanterns() + "colour = \"red\"\n";
    repo.thing("lanterns", &words, "lanterns.toml", b"lamp");
    let wrong = repo.wrong();
    assert!(wrong.contains("unknown field `colour`"), "{wrong}");
}

#[test]
fn missing_and_wrong_files_are_named() {
    let repo = Repo::filled("files");
    std::fs::remove_file(repo.0.join("shelf/party/poster.jpg")).unwrap();
    repo.write("shelf/party/clip.mp4", b"");
    let small = b"\xff\xd8\xff\xc0\x00\x11\x08\x00\x10\x00\x10";
    repo.write("shelf/lanterns/poster.jpg", small);
    repo.write("shelf/lanterns/clip.mp4", b"GIF89a......");
    repo.write("shelf/lanterns/lanterns.toml", b"changed");
    let wrong = repo.wrong();
    let sum = format!(
        "sha256 does not fit lanterns.toml, which has {}",
        sha256::hex(b"changed")
    );
    for part in [
        "shelf/party/thing.toml: poster.jpg is missing",
        "shelf/party/thing.toml: clip.mp4 is missing",
        "poster.jpg is not a JPEG of 1280 by 720",
        "clip.mp4 is not an MP4",
        sum.as_str(),
    ] {
        assert!(wrong.contains(part), "{part} is not in {wrong}");
    }
}

#[test]
fn a_heavy_picture_and_a_film_with_sound_are_named() {
    let repo = Repo::filled("weight");
    let mut poster = JPEG.to_vec();
    poster.resize(80 * 1024 + 1, 0);
    repo.write("shelf/party/poster.jpg", &poster);
    let sound = b"\x00\x00\x00\x18ftypisom....hdlr\0\0\0\0\0\0\0\0soun";
    repo.write("shelf/party/clip.mp4", sound);
    let mut clip = MP4.to_vec();
    clip.resize(1536 * 1024 + 1, 0);
    repo.write("shelf/lanterns/clip.mp4", &clip);
    let wrong = repo.wrong();
    for part in [
        "poster.jpg is over 80 KB",
        "clip.mp4 has sound",
        "clip.mp4 is over 1536 KB",
    ] {
        assert!(wrong.contains(part), "{part} is not in {wrong}");
    }
}

#[test]
fn a_show_that_does_not_open_is_not_listed() {
    let repo = Repo::new("show");
    let broken = "this is no show";
    let words = party().replace(
        &sha256::hex(SHOW.as_bytes()),
        &sha256::hex(broken.as_bytes()),
    );
    repo.thing("party", &words, "party.lumap.toml", broken.as_bytes());
    let wrong = repo.wrong();
    assert!(
        wrong.contains("party.lumap.toml does not open in lumap"),
        "{wrong}"
    );
}

/// The page is held to 1000 lines like every file, so a thing may add only one.
#[test]
fn a_thing_adds_one_line_to_the_page_and_to_the_index() {
    let lines = |things: usize| {
        let repo = Repo::new(&format!("lines-{things}"));
        for n in 0..things {
            let id = format!("lanterns-{n}");
            repo.thing(&id, &lanterns(), "lanterns.toml", b"lamp");
        }
        run(&repo.0, true).unwrap();
        ["index.html", "index.json"].map(|f| repo.made(f).lines().count())
    };
    let (two, three) = (lines(2), lines(3));
    assert_eq!([two[0] + 1, two[1] + 1], three);
}

#[test]
fn hidden_direction_and_zero_width_marks_are_refused_in_every_text_key() {
    let marks: [char; 12] = [
        '\u{061C}', '\u{200B}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}',
        '\u{202D}', '\u{202E}', '\u{2060}', '\u{2066}', '\u{FEFF}',
    ];
    let all_marks: Vec<char> = marks
        .into_iter()
        .chain(['\u{2067}', '\u{2068}', '\u{2069}'])
        .collect();
    let base = || lanterns() + "words = [\"glow\"]\n";
    let fields: [(&str, &str, &str); 10] = [
        ("name", "Paper <lanterns>", "name"),
        (
            "line",
            "Lanterns drift up the wall & gather round a lamp.",
            "line",
        ),
        (
            "about",
            "Paper lanterns rise slowly. They like the light.",
            "about",
        ),
        ("alt", "Paper lanterns over a dark wall", "alt"),
        ("made_by", "lumap", "made_by"),
        ("words", "glow", "words"),
        ("does", "Gathers round a lamp", "does"),
        ("settings", "Colour", "settings"),
        (
            "without.lamps",
            "They drift by themselves.",
            "without.lamps",
        ),
        ("changed", "They rise more slowly.", "changed"),
    ];
    for (idx, &mark) in all_marks.iter().enumerate() {
        let code = format!("U+{:04X}", mark as u32);
        for (label, needle, key) in fields {
            let repo = Repo::new(&format!("bidi-{idx}-{label}"));
            let words = base().replacen(needle, &format!("{needle}{mark}"), 1);
            repo.thing("lanterns", &words, "lanterns.toml", b"lamp");
            let wrong = repo.wrong();
            let want = format!("{key} holds a hidden character, {code}; take it out");
            assert!(wrong.contains(&want), "missing `{want}` in {wrong}");
        }
        // Taken-down form checks both `name` and `why`.
        for (label, text) in [
            (
                "removed-name",
                format!("name = \"Old{mark}\"\nremoved = \"2026-12-22\"\nwhy = \"Done\"\n"),
            ),
            (
                "removed-why",
                format!("name = \"Old\"\nremoved = \"2026-12-22\"\nwhy = \"Done{mark}\"\n"),
            ),
        ] {
            let key = if label == "removed-name" {
                "name"
            } else {
                "why"
            };
            let repo = Repo::new(&format!("bidi-{idx}-{label}"));
            repo.write("shelf/old/thing.toml", text.as_bytes());
            let wrong = repo.wrong();
            let want = format!("{key} holds a hidden character, {code}; take it out");
            assert!(wrong.contains(&want), "missing `{want}` in {wrong}");
        }
    }
    // Arabic, Hebrew, Hindi (with ZWNJ U+200C), and joined emoji (with ZWJ U+200D) pass.
    let repo = Repo::new("bidi-valid-scripts");
    let valid = lanterns()
        .replace("Paper <lanterns>", "فوانيس ورقية")
        .replace("made_by = \"lumap\"", "made_by = \"פנסי נייר\"")
        .replace(
            "Paper lanterns rise slowly. They like the light.",
            "कागज\u{200C}लालटेन धीरे उठते हैं \u{200D}👨\u{200D}👩\u{200D}👧",
        );
    repo.thing("lanterns", &valid, "lanterns.toml", b"lamp");
    build(&repo.0).unwrap();
}

#[test]
fn a_download_file_over_the_limit_is_refused() {
    let repo = Repo::new("oversize-file");
    repo.thing("lanterns", &lanterns(), "lanterns.toml", b"lamp");
    let path = repo.0.join("shelf/lanterns/lanterns.toml");
    let file = std::fs::File::create(&path).unwrap();
    file.set_len(thing::MAX_FILE as u64 + 1).unwrap();
    let wrong = repo.wrong();
    assert!(wrong.contains("lanterns.toml is over 10 MB"), "{wrong}");
}

#[test]
fn total_shelf_size_limit_refuses_when_exceeded() {
    assert!(thing::check_total_size(thing::MAX_SHELF_TOTAL, thing::MAX_SHELF_TOTAL).is_none());
    let msg = thing::check_total_size(thing::MAX_SHELF_TOTAL + 1, thing::MAX_SHELF_TOTAL).unwrap();
    assert!(msg.contains("shelf/: total size is over 256 MB"), "{msg}");
    // Verify total_size_bytes sums poster, clip, and download file across multiple things.
    let repo = Repo::filled("total-size-sum");
    let shelf = thing::all(&repo.0, "0.10.0").unwrap();
    assert!(shelf.problems.is_empty(), "{:?}", shelf.problems);
    let expected: usize = shelf
        .things
        .iter()
        .map(|t| t.poster.len() + t.clip.len() + t.size)
        .sum();
    assert_eq!(thing::total_size_bytes(&shelf.things), expected);
    assert!(expected > 0);
}

#[cfg(unix)]
#[test]
fn symlinks_in_shelf_and_site_shelf_are_refused() {
    use std::os::unix::fs::symlink;

    let outside = Repo::new("symlink-outside");
    outside.write("secret.txt", b"keep me");
    let secret = outside.0.join("secret.txt");
    outside.write("poster.jpg", JPEG);
    outside.write("thing.toml", lanterns().as_bytes());
    outside.write("thing-dir/thing.toml", lanterns().as_bytes());

    // Linked poster.jpg
    let repo = Repo::new("symlink-poster");
    repo.thing("lanterns", &lanterns(), "lanterns.toml", b"lamp");
    let poster_path = repo.0.join("shelf/lanterns/poster.jpg");
    std::fs::remove_file(&poster_path).unwrap();
    symlink(outside.0.join("poster.jpg"), &poster_path).unwrap();
    let wrong = repo.wrong();
    assert!(wrong.contains("poster.jpg is a symbolic link"), "{wrong}");

    // Linked thing.toml
    let repo = Repo::new("symlink-toml");
    repo.thing("lanterns", &lanterns(), "lanterns.toml", b"lamp");
    let toml_path = repo.0.join("shelf/lanterns/thing.toml");
    std::fs::remove_file(&toml_path).unwrap();
    symlink(outside.0.join("thing.toml"), &toml_path).unwrap();
    let wrong = repo.wrong();
    assert!(
        wrong.contains("shelf/lanterns/thing.toml: is a symbolic link"),
        "{wrong}"
    );

    // Linked thing folder under shelf/
    let repo = Repo::new("symlink-shelf-dir");
    std::fs::create_dir_all(repo.0.join("shelf")).unwrap();
    symlink(outside.0.join("thing-dir"), repo.0.join("shelf/lanterns")).unwrap();
    let wrong = repo.wrong();
    assert!(
        wrong.contains("shelf/lanterns: is a symbolic link"),
        "{wrong}"
    );

    // Linked folder under site/shelf/ pointing outside the repo
    let repo = Repo::filled("symlink-site-dir");
    std::fs::create_dir_all(repo.0.join("site/shelf")).unwrap();
    symlink(&outside.0, repo.0.join("site/shelf/escape")).unwrap();
    let err = run(&repo.0, true).unwrap_err().to_string();
    assert!(err.contains("symbolic link"), "{err}");
    assert!(secret.exists());
    assert_eq!(std::fs::read(&secret).unwrap(), b"keep me");
}
