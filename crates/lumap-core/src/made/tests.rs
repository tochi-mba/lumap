#![allow(clippy::unwrap_used)]

use super::*;
use std::collections::BTreeSet;

/// A made thing as a file holds it: never change this text, it is what people have saved.
const MOTHS: &str = r#"form = 1
id = "lamp-moths"
name = "Lamp moths"
kind = "room_effect"
line = "Small lights gather round your lamps."
version = 3
maker = "The moth club"
licence = "CC-BY-4.0"

[inputs.edges]
needed = true

[inputs.depth]
needed = true

[inputs.lamps]
needed = false
without = "The moths drift about the wall."

[inputs.time]

[recipe]
step = "blocks"
speed = 0.5

[[recipe.layers]]
what = "sparks"
"#;

/// The sentences `text` is refused with.
fn refused(text: &str) -> Vec<String> {
    match MadeThing::from_toml(text) {
        Err(MadeError::Wrong(wrong)) => wrong,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// The least a file may say, with `more` after it.
fn plain(more: &str) -> String {
    format!("form = 1\nid = \"a\"\nname = \"A\"\nkind = \"look\"\n{more}")
}

#[test]
fn a_saved_thing_reads_as_it_was_written() {
    let moths = MadeThing::from_toml(MOTHS).unwrap();
    assert_eq!(moths.id, "lamp-moths");
    assert_eq!(moths.name, "Lamp moths");
    assert_eq!(moths.kind, MadeKind::RoomEffect);
    assert_eq!(moths.line, "Small lights gather round your lamps.");
    assert_eq!(moths.version, 3);
    assert_eq!(moths.maker, "The moth club");
    assert_eq!(moths.licence, Some(Licence::CcBy));
    assert_eq!(moths.inputs.len(), 4);
    assert!(moths.inputs[&RoomInput::Edges].needed);
    assert_eq!(moths.inputs[&RoomInput::Time], InputUse::default());
    assert_eq!(
        moths.inputs[&RoomInput::Lamps].without,
        "The moths drift about the wall."
    );
    assert_eq!(moths.recipe["step"].as_str(), Some("blocks"));
    assert!(moths.missing_to_share().is_empty());
}

#[test]
fn a_thing_goes_to_text_and_back_unchanged() {
    let moths = MadeThing::from_toml(MOTHS).unwrap();
    let text = moths.to_toml().unwrap();
    assert_eq!(MadeThing::from_toml(&text).unwrap(), moths);

    let bare = MadeThing::from_toml(&plain("")).unwrap();
    assert_eq!(bare.version, 1);
    let text = bare.to_toml().unwrap();
    assert!(!text.contains("licence") && !text.contains("maker") && !text.contains('['));
    assert_eq!(MadeThing::from_toml(&text).unwrap(), bare);
}

#[test]
fn every_kind_licence_and_input_survives_the_file() {
    let mut thing = MadeThing::from_toml(MOTHS).unwrap();
    thing.inputs = RoomInput::ALL.map(|i| (i, InputUse::default())).into();
    for kind in MadeKind::ALL {
        thing.kind = kind;
        let back = MadeThing::from_toml(&thing.to_toml().unwrap()).unwrap();
        assert_eq!(back, thing);
    }
    for licence in Licence::ALL {
        thing.licence = Some(licence);
        let back = MadeThing::from_toml(&thing.to_toml().unwrap()).unwrap();
        assert_eq!(back, thing);
    }
    let labels: BTreeSet<_> = MadeKind::ALL.map(MadeKind::label).into();
    assert_eq!(labels.len(), MadeKind::ALL.len());
    let lines: BTreeSet<_> = Licence::ALL.map(Licence::line).into();
    assert_eq!(lines.len(), Licence::ALL.len());
}

#[test]
fn what_it_needs_comes_from_the_inputs_it_names() {
    let mut moths = MadeThing::from_toml(MOTHS).unwrap();
    // Edges and depth both come from one scan, and the time of day needs nothing.
    assert_eq!(moths.needs(), [RoomNeed::Scan]);
    assert_eq!(moths.better_with(), [RoomNeed::Lamp]);

    let inputs = RoomInput::ALL.map(|i| {
        (
            i,
            InputUse {
                needed: true,
                without: String::new(),
            },
        )
    });
    moths.inputs = inputs.into();
    let all = [
        RoomNeed::Scan,
        RoomNeed::Surface,
        RoomNeed::Camera,
        RoomNeed::Lamp,
        RoomNeed::Music,
    ];
    assert_eq!(moths.needs(), all);
    assert!(moths.better_with().is_empty());
    assert_eq!(
        all.map(RoomNeed::label),
        [
            "a scan of the room",
            "a surface",
            "a camera",
            "a lamp",
            "music"
        ]
    );
}

#[test]
fn every_input_says_what_it_carries() {
    for input in RoomInput::ALL {
        let names: BTreeSet<_> = input.fields().iter().map(|f| f.name).collect();
        assert!(!names.is_empty(), "{input:?}");
        assert_eq!(names.len(), input.fields().len(), "{input:?}");
        assert!(input.fields().iter().all(|f| f.about.ends_with('.')));
    }
    let lamp = RoomInput::Lamps.fields();
    assert!(lamp
        .iter()
        .any(|f| f.name == "place" && f.holds == FieldType::Place));
    assert!(RoomInput::Lamps.many() && !RoomInput::Music.many());

    let edges = RoomInput::Edges.fields();
    for name in ["distance", "outward_normal", "projectable", "anchors"] {
        assert!(
            edges
                .iter()
                .any(|f| f.name == name && f.holds == FieldType::Picture),
            "missing edges.{name}"
        );
    }
    let depth = RoomInput::Depth.fields();
    for name in ["relief", "occluders"] {
        assert!(
            depth
                .iter()
                .any(|f| f.name == name && f.holds == FieldType::Picture),
            "missing depth.{name}"
        );
    }
}

#[test]
fn unknown_kinds_inputs_licences_and_keys_are_refused_by_name() {
    assert_eq!(
        refused(&plain("").replace("look", "spell")),
        ["Its \"kind\" cannot be \"spell\". It can be: look, room_effect, mask, game, wall_app."]
    );
    assert_eq!(
        refused(&plain("[inputs.lampz]\nneeded = true\n")),
        ["The room has nothing called \"lampz\". It has: edges, surfaces, depth, people, hands, \
          lamps, music, time, mood."]
    );
    assert_eq!(
        refused(&plain("licence = \"mine\"\n")),
        [
            "Its \"licence\" cannot be \"mine\". It can be: CC0-1.0, CC-BY-4.0, CC-BY-NC-4.0, \
          PolyForm-Noncommercial-1.0.0."
        ]
    );
    assert_eq!(
        refused(&plain("program = \"run.exe\"\n[inputs.music]\nloud = 1\n")),
        [
            "[inputs.music] has \"loud\", which lumap does not know.",
            "It has \"program\", which lumap does not know."
        ]
    );
}

#[test]
fn everything_wrong_is_said_at_once() {
    let wrong = refused("maker = \"Sam\"\n");
    assert_eq!(
        wrong,
        [
            "It should say \"form = 1\".",
            "It does not say its \"kind\".",
            "Its \"id\" should be plain letters, digits, - or _, with no spaces.",
            "It has no \"name\"."
        ]
    );
    let said = MadeError::Wrong(wrong).to_string();
    assert!(said.starts_with("It should say \"form = 1\". It does not say its \"kind\"."));
}

#[test]
fn a_value_of_the_wrong_sort_is_said_in_words() {
    assert_eq!(
        refused("form = 1\nid = \"a\"\nname = \"A\"\nkind = 4\n"),
        ["Its \"kind\" cannot be that. It can be: look, room_effect, mask, game, wall_app."]
    );
    assert_eq!(
        refused(&plain("line = 4\ninputs = 5\nrecipe = 6\n")),
        [
            "\"line\" should be words in quotes.",
            "\"inputs\" should be a section, [inputs].",
            "\"recipe\" should be a section, [recipe]."
        ]
    );
    // Sorted: which of a section's keys is read first is the TOML crate's business.
    let mut inputs = refused(&plain(
        "[inputs]\nmusic = true\nlamps = { needed = \"yes\" }\n",
    ));
    inputs.sort();
    assert_eq!(
        inputs,
        [
            "\"music\" should be a section, [inputs.music].",
            "\"needed\" under lamps should be true or false."
        ]
    );
    for version in ["0", "-1", "\"2\"", "1.5"] {
        assert_eq!(
            refused(&plain(&format!("version = {version}\n"))),
            ["Its \"version\" should be a whole number, 1 or more."],
            "{version}"
        );
    }
}

#[test]
fn a_newer_form_and_a_broken_file_each_say_so() {
    let newer = MadeThing::from_toml("form = 2\nkind = \"dream\"\n").unwrap_err();
    assert_eq!(newer, MadeError::TooNew);
    assert!(newer.to_string().contains("newer lumap"));

    let broken = MadeThing::from_toml("form = 1\nid = \"a\"\nname = = 3\n").unwrap_err();
    assert!(
        matches!(broken, MadeError::Unreadable { line: 3, .. }),
        "{broken:?}"
    );
    assert!(broken.to_string().contains("Line 3:"));
}

#[test]
fn a_thing_with_something_wrong_is_never_written() {
    let mut thing = MadeThing::from_toml(MOTHS).unwrap();
    thing.id = "../moths".into();
    thing.name = "m".repeat(MAX_NAME + 1);
    thing.maker = "Sam\nand friends".into();
    let lamps = thing.inputs.get_mut(&RoomInput::Lamps).unwrap();
    lamps.without = "x".repeat(MAX_LINE + 1);
    assert_eq!(
        thing.to_toml(),
        Err(MadeError::Wrong(vec![
            "Its \"id\" should be plain letters, digits, - or _, with no spaces.".into(),
            "Its \"name\" is too long: 60 letters at most.".into(),
            "Its \"maker\" should be one line of plain words.".into(),
            "What it says about being without lamps is too long: 140 letters at most.".into(),
        ]))
    );
}

#[test]
fn keeping_asks_for_a_name_and_sharing_for_the_rest() {
    let kept = MadeThing::from_toml(&plain("")).unwrap();
    assert_eq!(
        kept.missing_to_share(),
        [
            "Say what it is in one line.",
            "Say who made it.",
            "Choose what others may do with it."
        ]
    );
}

#[test]
fn a_strangers_words_are_cut_short_and_made_printable() {
    let long = "k".repeat(500);
    let wrong = refused(&plain(&format!("{long} = 1\n\"a\\nb\" = 1\n")));
    assert_eq!(wrong.len(), 2);
    let short = format!("\"{}\"", "k".repeat(40));
    assert!(wrong.iter().any(|w| w.contains(&short)), "{wrong:?}");
    assert!(wrong.iter().any(|w| w.contains("\"a\\nb\"")), "{wrong:?}");
}
