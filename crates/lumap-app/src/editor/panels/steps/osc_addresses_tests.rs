//! Every address the code answers is in [`OSC_ADDRESSES`]: the code that answers is read as
//! text, the addresses its `match` arms name are found, and one missing from the table fails.
//!
//! What this reads: the arms written as a list of parts (`["cue", id, "go"] =>`), in the
//! functions [`ANSWERS`] names, and the arms written as one word where the function is handed
//! the last part alone. A name in an arm (`id`, `what`) stands for any word, so
//! `["piece", id, what]` asks only that some `/ambient/piece/<id>/...` is listed: the words an
//! inner `match what` goes on to name are not seen here. Nor are the arms of a function that is
//! not in [`ANSWERS`]: an arm that hands `rest` to a new one only asks that something under its
//! first words is listed, so add the new function to that list. Widgets, clocks, pets and the other
//! kinds of content with settings of their own answer through their own code, which the page
//! says it does not list.

use super::{Osc, OSC_ADDRESSES};

/// One function that answers addresses: its file, its name, the address it is handed the rest
/// of, and whether its arms are one word (the last part) and not a list.
struct Answers {
    file: &'static str,
    text: &'static str,
    function: &'static str,
    under: &'static str,
    one_word: bool,
}

macro_rules! answers {
    ($file:literal, $function:literal, $under:literal, $one_word:literal) => {
        Answers {
            file: $file,
            text: include_str!(concat!("../../../../../", $file)),
            function: $function,
            under: $under,
            one_word: $one_word,
        }
    };
}

const ANSWERS: &[Answers] = &[
    answers!(
        "lumap-session/src/state/control.rs",
        "dispatch_control",
        "",
        false
    ),
    answers!(
        "lumap-session/src/state/control.rs",
        "record_control",
        "/record",
        true
    ),
    answers!(
        "lumap-session/src/state/control_room_ext.rs",
        "dispatch_batch6_control",
        "",
        false
    ),
    answers!(
        "lumap-session/src/state/big_moment.rs",
        "moment_control",
        "",
        false
    ),
    answers!(
        "lumap-session/src/state/companion.rs",
        "companion_osc_control",
        "/companion",
        false
    ),
    answers!(
        "lumap-session/src/state/ambient_follower.rs",
        "follower_osc_control",
        "/ambient/follower",
        false
    ),
    answers!("lumap-core/src/project/params.rs", "apply_patch", "", false),
    answers!(
        "lumap-core/src/project/ambient.rs",
        "apply",
        "/ambient",
        false
    ),
    answers!("lumap-core/src/game/mod.rs", "apply", "/game", false),
    answers!("lumap-core/src/haptics/mod.rs", "apply", "/lightbar", false),
    answers!(
        "lumap-core/src/last_light/address.rs",
        "apply",
        "/ambient/last_light",
        true
    ),
];

/// Addresses the code compares whole, outside any `match`: the file, and the address.
const WHOLE: &[(&str, &str, &str)] = &[(
    "lumap-session/src/state/osc_queue.rs",
    include_str!("../../../../../lumap-session/src/state/osc_queue.rs"),
    "/screens/cover",
)];

/// Answered and left off the page on purpose, each with why.
const NOT_LISTED: &[(&str, &str)] = &[(
    "/lumap/follower",
    "a second name for /ambient/follower, which is the one listed",
)];

/// One part of an address an arm names.
#[derive(Debug, Clone, PartialEq)]
enum Part {
    /// One of these words.
    Words(Vec<String>),
    /// Any word.
    Any,
    /// Every part that follows (`rest @ ..`).
    Rest,
}

/// The text of `function`'s body, braces included.
fn body<'a>(text: &'a str, function: &str) -> &'a str {
    let at = text
        .find(&format!("fn {function}("))
        .unwrap_or_else(|| panic!("no fn {function}"));
    let open = at + text[at..].find("{\n").expect("a body");
    let mut depth = 0_usize;
    for (i, c) in text[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &text[open..=open + i];
                }
            }
            _ => {}
        }
    }
    panic!("fn {function} never closes");
}

/// The words in double quotes in `text`.
fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The parts between one pair of square brackets.
fn parts(inside: &str) -> Vec<Part> {
    let mut out = Vec::new();
    let (mut depth, mut item) = (0_i32, String::new());
    for c in inside.chars().chain([',']) {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if c == ',' && depth == 0 {
            let it = item.trim();
            if !it.is_empty() {
                let words = quoted(it);
                out.push(if it.ends_with("..") {
                    Part::Rest
                } else if words.is_empty() {
                    Part::Any
                } else {
                    Part::Words(words)
                });
            }
            item.clear();
        } else {
            item.push(c);
        }
    }
    out
}

/// The lists of parts a line's arm names: `["a", b] | ["c"] =>`, `(["a"], Kind { .. }) =>`
/// and `if let (["a"], Kind { .. }) =`.
fn lists(line: &str) -> Vec<Vec<Part>> {
    let line = line.trim().trim_start_matches("| ");
    if !(line.starts_with('[') || line.starts_with("([") || line.starts_with("if let ([")) {
        return Vec::new();
    }
    let pattern = line.split("=>").next().unwrap_or_default();
    let pattern = pattern.split("SourceKind").next().unwrap_or_default();
    pattern
        .split('[')
        .skip(1)
        .filter_map(|after| after.split(']').next())
        .map(parts)
        .collect()
}

/// A one-word arm: `"start" | "stop" =>`.
fn one_word(line: &str) -> Option<Part> {
    let line = line.trim().trim_start_matches("| ");
    let (pattern, _) = line.split_once("=>")?;
    let all_words = pattern
        .split('|')
        .all(|w| w.trim().len() > 2 && w.trim().starts_with('"') && w.trim().ends_with('"'));
    (line.starts_with('"') && all_words).then(|| Part::Words(quoted(pattern)))
}

fn under(address: &str) -> Vec<Part> {
    address
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| Part::Words(vec![s.to_string()]))
        .collect()
}

/// Every address `answers` names, each part a word or `None` for any word; and the starts of
/// addresses it hands on to other code (`rest @ ..` with nothing named under it).
fn named(answers: &Answers) -> (Vec<Vec<Option<String>>>, Vec<Vec<Option<String>>>) {
    let (mut whole, mut starts) = (Vec::new(), Vec::new());
    // The arms that opened a block for the rest of an address: their indent and their parts.
    let mut open: Vec<(usize, Vec<Part>)> = Vec::new();
    for line in body(answers.text, answers.function).lines() {
        if line.trim().is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        while open.last().is_some_and(|(at, _)| indent <= *at) {
            open.pop();
        }
        let mut base = under(answers.under);
        if let Some((_, outer)) = open.last() {
            base.clone_from(outer);
        }
        let mut found = lists(line);
        if answers.one_word {
            found.extend(one_word(line).map(|word| vec![word]));
        }
        for list in found {
            let mut full = base.clone();
            full.extend(list);
            let hands_on = full.last() == Some(&Part::Rest);
            if hands_on {
                full.pop();
                if line.trim_end().ends_with('{') {
                    open.push((indent, full.clone()));
                }
            }
            let mut spelled: Vec<Vec<Option<String>>> = vec![Vec::new()];
            for part in &full {
                spelled = match part {
                    Part::Words(words) => spelled
                        .iter()
                        .flat_map(|s| {
                            words.iter().map(move |w| {
                                let mut s = s.clone();
                                s.push(Some(w.clone()));
                                s
                            })
                        })
                        .collect(),
                    Part::Any | Part::Rest => spelled
                        .into_iter()
                        .map(|mut s| {
                            s.push(None);
                            s
                        })
                        .collect(),
                };
            }
            if hands_on {
                starts.extend(spelled);
            } else {
                whole.extend(spelled);
            }
        }
    }
    (whole, starts)
}

fn shown(address: &[Option<String>]) -> String {
    let parts: Vec<&str> = address
        .iter()
        .map(|p| p.as_deref().unwrap_or("<any>"))
        .collect();
    format!("/{}", parts.join("/"))
}

/// Whether the table's `row` is `address`, or (`start`) begins with it. A word of the code
/// needs the same word in the row, or a row part that offers it (`<r|g|b|a>`).
fn lists_it(row: &Osc, address: &[Option<String>], start: bool) -> bool {
    let row: Vec<&str> = row.address[1..].split('/').collect();
    let long_enough = if start {
        row.len() >= address.len()
    } else {
        row.len() == address.len()
    };
    long_enough
        && address.iter().zip(&row).all(|(word, in_row)| {
            word.as_deref().is_none_or(|word| {
                *in_row == word
                    || in_row
                        .strip_prefix('<')
                        .and_then(|r| r.strip_suffix('>'))
                        .is_some_and(|offers| offers.split('|').any(|o| o == word))
            })
        })
}

#[test]
fn every_address_the_code_answers_is_in_the_table() {
    let mut missing = Vec::new();
    let mut seen = 0;
    for answers in ANSWERS {
        let (whole, starts) = named(answers);
        assert!(
            !whole.is_empty() || !starts.is_empty(),
            "{} in {} names no address: has it moved?",
            answers.function,
            answers.file
        );
        for (addresses, start) in [(whole, false), (starts, true)] {
            for address in addresses {
                seen += 1;
                let said = shown(&address);
                let left_off = NOT_LISTED.iter().any(|(a, _)| said.starts_with(a));
                if !left_off
                    && !OSC_ADDRESSES
                        .iter()
                        .any(|row| lists_it(row, &address, start))
                {
                    missing.push(format!("{said} ({} in {})", answers.function, answers.file));
                }
            }
        }
    }
    for (file, text, address) in WHOLE {
        assert!(
            text.contains(&format!("\"{address}\"")),
            "{file} no longer answers {address}: take it out of WHOLE"
        );
        if !OSC_ADDRESSES.iter().any(|row| row.address == *address) {
            missing.push(format!("{address} ({file})"));
        }
    }
    assert!(seen > 100, "only {seen} addresses were found in the code");
    assert!(
        missing.is_empty(),
        "answered by the code and not in OSC_ADDRESSES:\n{}",
        missing.join("\n")
    );
}

#[test]
fn the_reader_finds_what_the_code_names() {
    let text = r#"
fn answer(segs: &[&str]) -> bool {
    match segs {
        ["cue", "go"] => true,
        ["ambient", verb @ ("on" | "off")] => {
            true
        }
        ["notify"] | ["notify", _] => true,
        ["paint", "clear"]
        | ["paint", "wipe"] => true,
        ["surface", id, rest @ ..] => {
            match rest {
                ["crop", axis] => true,
                _ => false,
            }
        }
        ["game", rest @ ..] => other(rest),
        _ => false,
    }
}
"#;
    let (whole, starts) = named(&Answers {
        file: "here",
        text,
        function: "answer",
        under: "/x",
        one_word: false,
    });
    let whole: Vec<String> = whole.iter().map(|a| shown(a)).collect();
    assert_eq!(
        whole,
        [
            "/x/cue/go",
            "/x/ambient/on",
            "/x/ambient/off",
            "/x/notify",
            "/x/notify/<any>",
            "/x/paint/clear",
            "/x/paint/wipe",
            "/x/surface/<any>/crop/<any>",
        ]
    );
    let starts: Vec<String> = starts.iter().map(|a| shown(a)).collect();
    assert_eq!(starts, ["/x/surface/<any>", "/x/game"]);

    let row = |address| Osc {
        address,
        what: "",
        takes: "",
        example: "",
    };
    let code = |words: &[&str]| -> Vec<Option<String>> {
        words
            .iter()
            .map(|w| (*w != "*").then(|| (*w).to_string()))
            .collect()
    };
    assert!(lists_it(
        &row("/source/<id>/color/<r|g|b|a>"),
        &code(&["source", "*", "color", "g"]),
        false
    ));
    assert!(!lists_it(
        &row("/cue/<id>/go"),
        &code(&["cue", "stop", "go"]),
        false
    ));
    assert!(!lists_it(
        &row("/cue/go"),
        &code(&["cue", "go", "now"]),
        false
    ));
    assert!(lists_it(
        &row("/game/lamp/<number>/rgb"),
        &code(&["game", "lamp"]),
        true
    ));
    assert!(!lists_it(&row("/game"), &code(&["game", "lamp"]), true));
}
