use super::*;
use crate::project::{demo_project, Source};

/// The demo room with a clock on the left wall, a candlelight look on the right one, and the
/// logo nicknamed "the shelf".
fn listing(why_not: Option<String>) -> AmbientListing {
    let mut p = demo_project();
    p.surfaces[2].nicknames = vec!["the shelf".into()];
    let clock = put_choices(&[])
        .into_iter()
        .find(|c| c.name == "clock")
        .unwrap();
    let PutContent::Kind(kind, _) = clock.content().unwrap() else {
        panic!("a clock is made for its piece")
    };
    p.sources.push(Source {
        id: "own-clock".into(),
        kind,
    });
    let candle = crate::looks::find("Candlelight").unwrap();
    p.sources.push(Source {
        id: "own-candle".into(),
        kind: candle.source_kind(),
    });
    p.ambient.pieces = vec![
        Piece::new("clock", "wall-left", "own-clock"),
        Piece::new("candle", "wall-right", "own-candle"),
    ];
    AmbientListing::build(
        &p,
        &["clock"],
        true,
        why_not,
        put_choices(&[("rain", "Rain on the window")]),
    )
}

fn what(name: &str) -> PieceWhat {
    PieceWhat {
        name: Some(name.into()),
        ..PieceWhat::default()
    }
}

#[test]
fn the_listing_names_every_piece_and_surface_in_words() {
    let l = listing(None);
    assert!(l.may_change && l.on_wall);
    assert_eq!(l.surfaces.len(), 3);
    assert_eq!(l.pieces[0].shows, "clock");
    assert!(l.pieces[0].drawn_now && !l.pieces[1].drawn_now);
    assert_eq!(l.pieces[1].shows, "Candlelight");
    let names: Vec<&str> = l.can_put.iter().map(|c| c.name.as_str()).collect();
    for n in [
        "clock",
        "globe",
        "box hole",
        "sprite",
        "Candlelight",
        "rain",
        "weather local",
    ] {
        assert!(names.contains(&n), "{n} missing from {names:?}");
    }
    let json = serde_json::to_value(&l).unwrap();
    assert_eq!(json["protocol"], "lumap.companion.v1");
    assert_eq!(json["surfaces"][2]["nicknames"][0], "the shelf");
}

#[test]
fn remove_the_clock_by_what_it_shows() {
    let l = listing(None);
    let req: AmbientRequest =
        serde_json::from_str(r#"{"op":"remove","shows":"the clock"}"#).unwrap();
    let op = l.resolve(&req).unwrap();
    assert_eq!(
        op,
        AmbientOp::Remove {
            pieces: vec!["clock".into()]
        }
    );
    assert_eq!(op.says(), "take down clock");
    // Every piece on a place, named alone.
    let on_right = l
        .resolve(&AmbientRequest::Remove {
            piece: None,
            shows: None,
            place: Some("surface 2".into()),
            all: false,
        })
        .unwrap();
    assert_eq!(
        on_right,
        AmbientOp::Remove {
            pieces: vec!["candle".into()]
        }
    );
}

#[test]
fn a_globe_goes_on_surface_2_and_on_a_nickname() {
    let l = listing(None);
    let req: AmbientRequest =
        serde_json::from_str(r#"{"op":"put","what":{"illusion":"globe"},"place":"surface 2"}"#)
            .unwrap();
    let AmbientOp::Put {
        choice,
        surface,
        zone,
    } = l.resolve(&req).unwrap()
    else {
        panic!("a put")
    };
    assert_eq!(
        (choice.name.as_str(), surface.as_str(), zone),
        ("globe", "wall-right", None)
    );
    let PutContent::Kind(SourceKind::Illusion(cfg), _) = choice.content().unwrap() else {
        panic!("a globe is an illusion")
    };
    assert_eq!(cfg.shape, IllusionShape::Globe);
    assert!(cfg.viewpoint.is_empty(), "no camera or viewpoint needed");
    let on_shelf = l
        .resolve(&AmbientRequest::Put {
            what: what("the globe"),
            place: "on the shelf".into(),
            zone: Some("top left".into()),
        })
        .unwrap();
    assert!(
        matches!(&on_shelf, AmbientOp::Put { surface, zone: Some(z), .. } if surface == "logo" && z[0] < 0.1),
        "{on_shelf:?}"
    );
    assert_eq!(on_shelf.says(), "put the globe on logo");
}

#[test]
fn unclear_requests_come_back_with_candidates() {
    let mut l = listing(None);
    // Two clocks: which one?
    l.pieces.push(ListedPiece {
        id: "clock-2".into(),
        surface: "logo".into(),
        shows: "hands clock".into(),
        zone: None,
        visible: true,
        drawn_now: true,
        sound: None,
    });
    let e = l
        .resolve(&AmbientRequest::Remove {
            piece: None,
            shows: Some("clock".into()),
            place: None,
            all: false,
        })
        .unwrap_err();
    assert_eq!(e.candidates, ["clock", "clock-2"]);
    let both = l
        .resolve(&AmbientRequest::Remove {
            piece: None,
            shows: Some("clock".into()),
            place: None,
            all: true,
        })
        .unwrap();
    assert!(matches!(both, AmbientOp::Remove { pieces } if pieces.len() == 2));
    let e = l
        .choice(&PieceWhat {
            widget: Some("clock".into()),
            look: Some("Starfield".into()),
            ..PieceWhat::default()
        })
        .unwrap_err();
    assert!(e.message.starts_with("Say what"));
    assert!(l
        .choice(&what("a unicorn"))
        .unwrap_err()
        .candidates
        .is_empty());
    let e = l
        .resolve(&AmbientRequest::Put {
            what: what("globe"),
            place: "the ceiling".into(),
            zone: None,
        })
        .unwrap_err();
    assert_eq!(e.candidates.len(), 3);
    let e = l
        .resolve(&AmbientRequest::Put {
            what: what("globe"),
            place: "logo".into(),
            zone: Some("somewhere nice".into()),
        })
        .unwrap_err();
    assert!(e.candidates.contains(&"middle".to_string()));
    let e = l
        .resolve(&AmbientRequest::Remove {
            piece: None,
            shows: Some("weather".into()),
            place: None,
            all: false,
        })
        .unwrap_err();
    assert!(
        e.message.contains("It has: clock (clock on wall-left)"),
        "{e}"
    );
    assert!(l
        .resolve(&AmbientRequest::Remove {
            piece: None,
            shows: None,
            place: None,
            all: false,
        })
        .is_err());
    assert!(l
        .resolve(&AmbientRequest::Move {
            piece: Some("nope".into()),
            shows: None,
            place: None,
            to: "logo".into(),
            zone: None,
        })
        .is_err());
}

#[test]
fn replace_move_set_show_and_hide_resolve() {
    let l = listing(None);
    let op = l
        .resolve(&AmbientRequest::Replace {
            piece: None,
            shows: None,
            place: Some("left".into()),
            what: PieceWhat {
                look: Some("starfield".into()),
                ..PieceWhat::default()
            },
        })
        .unwrap();
    assert!(
        matches!(&op, AmbientOp::Replace { piece, choice } if piece == "clock" && choice.name == "Starfield")
    );
    assert_eq!(op.says(), "show the Starfield on clock");
    let op = l
        .resolve(&AmbientRequest::Move {
            piece: Some("CLOCK".into()),
            shows: None,
            place: None,
            to: "the shelf".into(),
            zone: Some("whole".into()),
        })
        .unwrap();
    assert_eq!(
        op,
        AmbientOp::Move {
            piece: "clock".into(),
            surface: "logo".into(),
            zone: None
        }
    );
    assert_eq!(op.says(), "move clock to logo");
    let op = l
        .resolve(&AmbientRequest::Set {
            piece: None,
            shows: Some("candlelight".into()),
            place: None,
            visible: Some(false),
            day_parts: Some(vec!["Evening".into()]),
        })
        .unwrap();
    assert_eq!(op.says(), "switch candle off");
    assert!(
        matches!(&op, AmbientOp::Set { day_parts: Some(d), .. } if d == &["evening".to_string()])
    );
    let bad = l
        .resolve(&AmbientRequest::Set {
            piece: Some("candle".into()),
            shows: None,
            place: None,
            visible: None,
            day_parts: Some(vec!["teatime".into()]),
        })
        .unwrap_err();
    assert!(!bad.candidates.is_empty());
    assert!(l
        .resolve(&AmbientRequest::Set {
            piece: Some("candle".into()),
            shows: None,
            place: None,
            visible: None,
            day_parts: None,
        })
        .is_err());
    assert_eq!(
        l.resolve(&AmbientRequest::Show).unwrap().says(),
        "show the ambient scene"
    );
    assert_eq!(
        l.resolve(&AmbientRequest::Hide).unwrap().says(),
        "hide the ambient scene"
    );
    let on = AmbientOp::Set {
        piece: "x".into(),
        visible: Some(true),
        day_parts: None,
    };
    assert_eq!(on.says(), "switch x on");
    let hours = AmbientOp::Set {
        piece: "x".into(),
        visible: None,
        day_parts: Some(Vec::new()),
    };
    assert_eq!(hours.says(), "set the hours of x");
}

#[test]
fn nothing_resolves_while_changes_are_refused() {
    let l = listing(Some("A show is running.".into()));
    assert!(!l.may_change);
    let e = l.resolve(&AmbientRequest::Show).unwrap_err();
    assert_eq!(e.message, "A show is running.");
}

#[test]
fn every_choice_has_content_and_every_kind_has_words() {
    for c in put_choices(&[("rain", "Rain")]) {
        assert!(c.content().is_some(), "{c:?}");
    }
    assert!(PutChoice::new("teapot", ChoiceKind::Widget, "Teapot")
        .content()
        .is_none());
    assert!(PutChoice::new("cube", ChoiceKind::Illusion, "Cube")
        .content()
        .is_none());
    assert_eq!(
        PutChoice::new("rain", ChoiceKind::Soundscape, "Rain").content(),
        Some(PutContent::Sound("soundscape:rain".into()))
    );
    let words_of = |k: SourceKind| kind_in_words(&k);
    assert_eq!(
        words_of(SourceKind::NowPlaying(NowPlaying::default())),
        "now playing"
    );
    assert_eq!(
        words_of(SourceKind::DeviceStatus(DeviceStatus::default())),
        "devices"
    );
    assert_eq!(
        words_of(SourceKind::Widget(WidgetConfig::preset(
            WidgetKind::WeatherLocal
        ))),
        "weather forecast"
    );
    assert_eq!(
        words_of(SourceKind::Image {
            path: "photos/cat.png".into()
        }),
        "cat"
    );
    assert_eq!(
        words_of(SourceKind::Pet(crate::pet::PetConfig::default())),
        "pet"
    );
    for shape in IllusionShape::ALL {
        let w = words_of(SourceKind::Illusion(IllusionConfig {
            shape,
            ..IllusionConfig::default()
        }));
        assert!(illusion_named(&w).is_some(), "{w}");
    }
    let p = demo_project();
    let piece = Piece::new("x", "logo", "missing-source");
    assert_eq!(piece_in_words(&p, &piece), "missing-source");
    assert_eq!(
        zone_named("bottom right"),
        Some(Some([0.55, 0.55, 0.4, 0.4]))
    );
    assert_eq!(zone_named("middle"), Some(Some([0.3, 0.3, 0.4, 0.4])));
    assert_eq!(zone_named("top"), Some(Some([0.05, 0.05, 0.9, 0.4])));
    assert_eq!(zone_named("right"), Some(Some([0.55, 0.05, 0.4, 0.9])));
    assert_eq!(zone_named(""), Some(None));
}

#[test]
fn a_look_somebody_tinted_is_still_called_by_its_name() {
    let mut kind = crate::looks::find("Campfire").unwrap().source_kind();
    if let SourceKind::Generator { color, speed, .. } = &mut kind {
        (*color, *speed) = ([0.1, 0.2, 1.0, 1.0], 0.3);
    }
    assert_eq!(kind_in_words(&kind), "Campfire");
}

#[test]
fn an_occasion_offers_the_looks_that_suit_it() {
    let l = listing(None);
    let why = l.choice(&what("halloween")).unwrap_err();
    assert!(why.candidates.contains(&"Somebody's in there".to_string()));
    assert!(why.message.contains("Which one?"), "{why}");
    let globe = PieceWhat {
        illusion: Some("halloween".into()),
        ..PieceWhat::default()
    };
    assert!(l.choice(&globe).unwrap_err().candidates.is_empty());
    let nothing = l.choice(&what("dentist")).unwrap_err();
    assert_eq!(nothing.message, "Nothing called \"dentist\" can be put up.");
}
