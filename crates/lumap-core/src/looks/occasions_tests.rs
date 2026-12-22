use super::*;
use crate::project::RoomEffect;

fn found(query: &str) -> Vec<&'static str> {
    LOOKS
        .iter()
        .filter(|l| matches(query, l))
        .map(|l| l.name)
        .collect()
}

#[test]
fn every_name_an_occasion_gives_is_a_look_or_an_effect_and_no_word_is_in_two() {
    let mut seen = std::collections::HashSet::new();
    for o in OCCASIONS {
        assert!(!o.looks.is_empty(), "{:?} finds a look", o.words);
        for name in o.looks {
            assert!(LOOKS.iter().any(|l| l.name == *name), "{name} is a look");
        }
        for name in o.effects {
            assert!(
                RoomEffect::ALL.iter().any(|e| e.label() == *name),
                "{name} is a room effect"
            );
        }
        for word in o.words {
            assert!(seen.insert(*word), "{word} is in one occasion");
            assert_eq!(*word, word.to_lowercase());
            for name in o.looks {
                assert!(found(word).contains(name), "{word} finds {name}");
            }
        }
    }
    for word in TRY {
        assert!(found(word).len() >= 4, "{word} is worth offering");
    }
}

#[test]
fn occasions_and_moods_find_looks_that_suit_them() {
    assert!(found("halloween").contains(&"Somebody's in there"));
    assert!(found("Christmas").contains(&"Frost crystal"));
    assert_eq!(found("snow"), ["Frost crystal"]);
    assert!(found("birthday").contains(&"Disco floor"));
    assert!(found("sleep").contains(&"Starfield"));
    assert!(found("kids").contains(&"Tetris"));
    // As it is typed, in a sentence, and with a word that adds nothing.
    assert!(found("hallow").contains(&"Somebody's in there"));
    assert_eq!(found("something for halloween"), found("halloween"));
    assert_eq!(found("Halloween night"), found("halloween"));
    assert!(found("valentine's day").contains(&"Anniversary"));
    // Two occasions find what suits either.
    let both = found("christmas party");
    assert!(both.contains(&"Frost crystal") && both.contains(&"Disco floor"));
}

#[test]
fn a_day_people_decorate_for_is_near_in_its_weeks_and_its_word_finds_looks() {
    let word = |month, day| near(month, day).map(|(word, _)| word);
    assert_eq!(word(12, 22), Some("christmas"));
    assert_eq!(word(12, 27), None);
    assert_eq!(word(11, 30), None);
    assert_eq!(word(10, 31), Some("halloween"));
    assert_eq!(word(2, 14), Some("valentine"));
    assert_eq!(word(7, 1), None);
    for (word, name, _, _) in DECORATED {
        assert!(found(word).len() >= 3, "{name} has something to show");
    }
}

#[test]
fn a_search_with_no_honest_match_finds_nothing() {
    for query in ["zzznomatchzz", "football", "dentist", "disco zzznomatchzz"] {
        assert_eq!(found(query), Vec::<&str>::new(), "{query}");
    }
    // A word that means a season is that season, not every "falling" in a description.
    let fall = found("fall");
    assert!(fall.contains(&"Sky lanterns"));
    assert!(!fall.contains(&"Tetris"), "{fall:?}");
    assert!(!found("snow").contains(&"Campfire"));
}

#[test]
fn names_groups_and_descriptions_are_found_as_before() {
    assert_eq!(found("").len(), LOOKS.len());
    assert_eq!(found("disco floor"), ["Disco floor"]);
    assert_eq!(found(" campFIRE "), ["Campfire"]);
    assert_eq!(found("wireframe"), ["Wire cube"], "from its description");
    let edges = found("edges");
    assert!(edges.contains(&"Scanner") && edges.contains(&"Edge chase"));
    // The words may stand apart and in any order.
    assert_eq!(found("floor disco"), ["Disco floor"]);
    assert_eq!(found("crystal frost"), ["Frost crystal"]);
}

#[test]
fn an_occasion_finds_room_effects_too() {
    let effects = |query: &str| -> Vec<&str> {
        RoomEffect::ALL
            .iter()
            .filter(|e| effect_matches(query, e.label(), e.blurb()))
            .map(|e| e.label())
            .collect()
    };
    assert_eq!(effects("christmas"), ["Snow that settles"]);
    assert!(effects("halloween").contains(&"Shadow monsters"));
    assert_eq!(effects("room").len(), RoomEffect::ALL.len());
    assert_eq!(effects("marble"), ["Marble run"]);
    assert!(effects("dentist").is_empty());
}

#[test]
fn a_sentence_gives_its_looks_best_first() {
    let names: Vec<_> = suited("make it cosy for the kids")
        .iter()
        .map(|l| l.name)
        .collect();
    assert_eq!(names[0], "Hearth embers");
    assert!(names.contains(&"Tetris"));
    assert_eq!(
        names
            .iter()
            .filter(|n| **n == "Lantern attic village")
            .count(),
        1,
        "once, though it suits both"
    );
    assert!(suited("put a picture on the door").is_empty());
}
