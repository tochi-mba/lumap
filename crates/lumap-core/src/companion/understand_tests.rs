use super::*;
use crate::companion::ambient::{put_choices, AmbientOp, ListedPiece, PieceWhat};
use crate::companion::places::RoomPin;
use std::time::{Duration, Instant};

fn surf(
    id: &str,
    number: usize,
    across: f64,
    y: f64,
    nick: &[&str],
    features: &[&str],
    pins: &[&str],
) -> RoomSurface {
    RoomSurface {
        id: id.into(),
        name: id.replace('-', " "),
        nicknames: nick.iter().map(|s| (*s).to_string()).collect(),
        features: features.iter().map(|s| (*s).to_string()).collect(),
        pins: pins
            .iter()
            .map(|p| RoomPin {
                name: (*p).to_string(),
                at: [0.25, 0.5],
                output_at: [across, y],
            })
            .collect(),
        number,
        projector: "proj-1".into(),
        center: [across, y],
        size: [0.2, 0.3],
        area: 0.2,
        across,
    }
}

fn test_listing() -> AmbientListing {
    AmbientListing {
        protocol: crate::companion::PROTOCOL_VERSION.into(),
        may_change: true,
        why_not: None,
        on_wall: true,
        surfaces: vec![
            surf(
                "wall-left",
                1,
                0.2,
                0.5,
                &["left wall"],
                &["door"],
                &["light switch"],
            ),
            surf("wall-main", 2, 0.5, 0.5, &["the big wall"], &[], &[]),
            surf("shelf-left", 3, 0.7, 0.25, &["left shelf"], &[], &[]),
            surf("shelf-right", 4, 0.9, 0.25, &["right shelf"], &[], &[]),
        ],
        pieces: vec![
            ListedPiece {
                id: "clock".into(),
                surface: "wall-left".into(),
                shows: "clock".into(),
                zone: Some([0.1, 0.1, 0.3, 0.2]),
                visible: true,
                drawn_now: true,
                sound: None,
            },
            ListedPiece {
                id: "globe".into(),
                surface: "wall-main".into(),
                shows: "globe".into(),
                zone: None,
                visible: true,
                drawn_now: true,
                sound: None,
            },
            ListedPiece {
                id: "candlelight".into(),
                surface: "shelf-left".into(),
                shows: "Candlelight".into(),
                zone: None,
                visible: true,
                drawn_now: true,
                sound: None,
            },
        ],
        can_put: put_choices(&[("rain", "Rain"), ("hearth", "Hearth")]),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Expect {
    Do,
    Ask,
    NotMine,
}

const REAL_SENTENCE_CASES: &[(&str, Expect)] = &[
    // --- 40 put / show / add sentences ---
    ("put a globe on the left shelf", Expect::Do),
    ("put a clock on the big wall", Expect::Do),
    ("put a hands clock on surface 2", Expect::Do),
    ("put candlelight on the right shelf", Expect::Do),
    ("put starfield on wall-left", Expect::Do),
    ("put northern lights on the door", Expect::Do),
    ("put a globe on the top left of the big wall", Expect::Do),
    ("put a clock in the middle of the right shelf", Expect::Do),
    ("put a clock by the light switch", Expect::Do),
    ("put a globe near the light switch", Expect::Do),
    ("add a clock on the left wall", Expect::Do),
    ("add campfire to the big wall", Expect::Do),
    ("add rain on the left shelf", Expect::Do),
    ("add hearth onto surface 3", Expect::Do),
    ("show a weather forecast on the right shelf", Expect::Do),
    ("show now playing on wall-main", Expect::Do),
    ("show devices on surface 1", Expect::Do),
    ("place a sprite on the right shelf", Expect::Do),
    ("stick a box hole on surface 4", Expect::Do),
    ("display a countdown on the big wall", Expect::Do),
    ("put up a globe on the left shelf", Expect::Do),
    ("put a globe up on the right shelf", Expect::Do),
    ("please put a clock on the left shelf", Expect::Do),
    ("can you put a globe on the big wall", Expect::Do),
    ("could you add starfield on the right shelf", Expect::Do),
    ("put a clock there", Expect::Do),
    ("put an analog clock on the big wall", Expect::Do),
    ("put a digital clock on the right shelf", Expect::Do),
    ("add a pomodoro on the left shelf", Expect::Do),
    ("put a moon on the big wall", Expect::Do),
    ("put a quote on the right shelf", Expect::Do),
    ("put a photo frame on the left wall", Expect::Do),
    ("put a habit grid on the big wall", Expect::Do),
    ("put an audio scope on the big wall", Expect::Do),
    ("put cherry blossoms on the left shelf", Expect::Do),
    ("put rain on glass on the right shelf", Expect::Do),
    ("put a globe on the shelf", Expect::Ask),
    ("put a clock on the shelf", Expect::Ask),
    ("put a globe on the ceiling", Expect::Ask),
    ("put a globe", Expect::Do), // uses fresh ctx.last_surface
    // --- 30 remove / take down / clear / hide / replace / move / swap ---
    ("take down the clock", Expect::Do),
    ("take the clock down", Expect::Do),
    ("take down the globe", Expect::Do),
    ("remove the clock", Expect::Do),
    ("remove the globe from the big wall", Expect::Do),
    ("remove candlelight", Expect::Do),
    ("delete the clock", Expect::Do),
    ("clear the left shelf", Expect::Do),
    ("remove everything on the left wall", Expect::Do),
    ("take down all the clocks", Expect::Do),
    ("hide the clock", Expect::Do),
    ("turn off the clock", Expect::Do),
    ("turn the globe off", Expect::Do),
    ("switch candlelight off", Expect::Do),
    ("turn on the clock", Expect::Do),
    ("replace the clock with a hands clock", Expect::Do),
    ("replace candlelight with starfield", Expect::Do),
    ("change the globe to campfire", Expect::Do),
    ("switch the clock to weather", Expect::Do),
    ("move the clock to the right shelf", Expect::Do),
    ("move the globe onto the left wall", Expect::Do),
    ("move candlelight to surface 4", Expect::Do),
    ("move the clock to the top left of the big wall", Expect::Do),
    ("move it up", Expect::Do),
    ("move it down", Expect::Do),
    ("move it to the middle", Expect::Do),
    ("move the clock up", Expect::Do),
    ("take it down", Expect::Do),
    ("swap the clock and the globe", Expect::Do),
    ("swap candlelight with the globe", Expect::Do),
    // --- 8 hide / show room ---
    ("hide the room", Expect::Do),
    ("hide ambient", Expect::Do),
    ("hide everything", Expect::Do),
    ("lights out", Expect::Do),
    ("clear the wall", Expect::Do),
    ("show the room", Expect::Do),
    ("show ambient", Expect::Do),
    ("wake the wall", Expect::Do),
    // --- 8 brightness ---
    ("brighter", Expect::Do),
    ("make it brighter", Expect::Do),
    ("turn it up", Expect::Do),
    ("dimmer", Expect::Do),
    ("dim the room", Expect::Do),
    ("make it dimmer", Expect::Do),
    ("set brightness to 40 percent", Expect::Do),
    ("brightness 75", Expect::Do),
    // --- 10 quiet / shh / wake up ---
    ("quiet", Expect::Do),
    ("shh", Expect::Do),
    ("shhh", Expect::Do),
    ("be quiet", Expect::Do),
    ("mute", Expect::Do),
    ("mute the room", Expect::Do),
    ("quiet for an hour", Expect::Do),
    ("quiet for 15 minutes", Expect::Do),
    ("wake up", Expect::Do),
    ("unmute", Expect::Do),
    // --- 12 focus / dnd / evening / wind-down ---
    ("focus", Expect::Do),
    ("focus mode", Expect::Do),
    ("dnd", Expect::Do),
    ("do not disturb", Expect::Do),
    ("turn on focus mode", Expect::Do),
    ("stop focus", Expect::Do),
    ("turn off dnd", Expect::Do),
    ("evening", Expect::Do),
    ("wind down", Expect::Do),
    ("wind-down", Expect::Do),
    ("night mode", Expect::Do),
    ("turn off evening", Expect::Do),
    // --- 13 companion move / pin / look / avoid pin ---
    ("come here", Expect::Do),
    ("go to the left wall", Expect::Do),
    ("go to the big wall", Expect::Do),
    ("go home", Expect::Do),
    ("pin here", Expect::Do),
    ("unpin", Expect::Do),
    ("follow me", Expect::Do),
    ("look at me", Expect::Do),
    ("point at the light switch", Expect::Do),
    ("point at the left shelf", Expect::Do),
    ("don't cover the light switch", Expect::Do),
    ("keep away from the light switch", Expect::Do),
    ("avoid the light switch", Expect::Do),
    // --- 10 memory pins & timers ---
    ("pin grab keys on the door", Expect::Do),
    ("remember water plants on the left shelf", Expect::Do),
    ("pin check oven by the light switch", Expect::Do),
    ("unpin grab keys", Expect::Do),
    ("timer 5 minutes", Expect::Do),
    ("set a 10 minute timer for tea", Expect::Do),
    ("timer 30 seconds", Expect::Do),
    ("timer 1 hour", Expect::Do),
    ("pomodoro", Expect::Do),
    ("timer 15 minutes pasta on the left shelf", Expect::Do),
    // --- 11 meta / undo / say literal ---
    ("undo", Expect::Do),
    ("undo that", Expect::Do),
    ("undo all that", Expect::Do),
    ("undo everything", Expect::Do),
    ("put it back", Expect::Do),
    ("what time is it", Expect::Do),
    ("what's the time", Expect::Do),
    ("what can you do", Expect::Do),
    ("stop", Expect::Do),
    ("say: Dinner!", Expect::Do),
    ("say: Welcome home, grab a seat!", Expect::Do),
    // --- 8 1-letter typo tolerance (>= 5 chars uniquely matching listing) ---
    ("put a glboe on the left shelf", Expect::Do),
    ("put a clokc on the big wall", Expect::Do),
    ("put a globe on the left shlef", Expect::Do),
    ("put candlelght on the right shelf", Expect::Do),
    ("put a clack on the left wall", Expect::Do),
    ("put a globs on the right shelf", Expect::Do),
    ("remove the clokc", Expect::Do),
    ("take down the glboe", Expect::Do),
    // --- 50 strict NotMine refusals ---
    (
        "put a globe on the left shelf like in that film",
        Expect::NotMine,
    ),
    (
        "put a clock on the big wall because I forgot",
        Expect::NotMine,
    ),
    ("dim the room if nobody is watching", Expect::NotMine),
    (
        "move the clock to the right shelf tomorrow",
        Expect::NotMine,
    ),
    ("hide the room after dinner", Expect::NotMine),
    (
        "put a globe on the left shelf and play jazz",
        Expect::NotMine,
    ),
    (
        "put a clock by the light switch unless a show runs",
        Expect::NotMine,
    ),
    ("take down the clock when I leave", Expect::NotMine),
    ("brighter while we eat", Expect::NotMine),
    ("quiet until my call ends", Expect::NotMine),
    ("timer 5 minutes maybe later", Expect::NotMine),
    ("pin keys on the door before Friday", Expect::NotMine),
    ("put a dinosaur on the left shelf", Expect::NotMine),
    ("put a holographic dragon on the big wall", Expect::NotMine),
    ("show my Google Calendar on the left shelf", Expect::NotMine),
    ("remove the painting", Expect::NotMine),
    ("move the sofa to the kitchen", Expect::NotMine),
    ("swap my phone and laptop", Expect::NotMine),
    ("tell me a joke", Expect::NotMine),
    ("what is the capital of France", Expect::NotMine),
    ("write a poem about rain", Expect::NotMine),
    ("explain quantum physics", Expect::NotMine),
    ("how tall is Mount Everest", Expect::NotMine),
    ("recommend a movie", Expect::NotMine),
    ("what's the weather in Tokyo", Expect::NotMine),
    ("play Spotify", Expect::NotMine),
    ("send an email to Bob", Expect::NotMine),
    ("call mom", Expect::NotMine),
    ("search the web for recipes", Expect::NotMine),
    ("why is the sky blue", Expect::NotMine),
    ("who won the game last night", Expect::NotMine),
    ("sing me a song", Expect::NotMine),
    ("translate hello to Spanish", Expect::NotMine),
    ("do my homework", Expect::NotMine),
    ("hello there", Expect::NotMine),
    ("good morning how are you", Expect::NotMine),
    ("tell me a bedtime story", Expect::NotMine),
    ("make coffee", Expect::NotMine),
    ("order pizza", Expect::NotMine),
    ("turn on the oven", Expect::NotMine),
    ("open YouTube", Expect::NotMine),
    ("set an alarm for 7am tomorrow", Expect::NotMine),
    (
        "remind me to buy milk when I get to the store",
        Expect::NotMine,
    ),
    ("calculate 23 times 17", Expect::NotMine),
    ("what do you think of modern art", Expect::NotMine),
    ("design a cyberpunk show for Saturday", Expect::NotMine),
    (
        "make the room look like a cozy Parisian cafe",
        Expect::NotMine,
    ),
    ("suggest three colors for a wedding", Expect::NotMine),
    ("turn up the air conditioning", Expect::NotMine),
    ("turn on the light", Expect::NotMine),
];

#[test]
fn the_200_real_sentences() {
    let listing = test_listing();
    let ctx = TalkContext {
        last_thing: Some("clock".into()),
        last_surface: Some("shelf-left".into()),
        updated_at: Some(Instant::now()),
        ..Default::default()
    };
    let cases = REAL_SENTENCE_CASES;

    assert_eq!(cases.len(), 200, "must have exact 200 sentences");
    let refused = cases.iter().filter(|(_, e)| *e == Expect::NotMine).count();
    assert_eq!(refused, 50, "must include 50 strict NotMine refusals");

    for (idx, (sentence, expected)) in cases.iter().enumerate() {
        let got = understand(sentence, &listing, &ctx);
        let tag = match got {
            Understood::Do(_) => Expect::Do,
            Understood::Ask(_) => Expect::Ask,
            Understood::NotMine => Expect::NotMine,
        };
        assert!(
            tag == *expected,
            "case #{idx} {sentence:?}: expected {}, got {got:?}",
            match expected {
                Expect::Do => "Do",
                Expect::Ask => "Ask",
                Expect::NotMine => "NotMine",
            }
        );
    }
}

#[test]
fn clarification_and_two_minute_context_follow_ups() {
    let mut listing = test_listing();
    let mut ctx = TalkContext::default();

    // 1. Ambiguous shelf asks back with candidates.
    let Understood::Ask(q) = understand("put a globe on the shelf", &listing, &ctx) else {
        panic!("expected Ask");
    };
    assert_eq!(q.candidates, vec!["shelf-left", "shelf-right"]);
    ctx.set_question(&q);

    // 2. "the left one" resolves to shelf-left.
    let Understood::Do(intent) = understand("the left one", &listing, &ctx) else {
        panic!("expected Do after 'the left one'");
    };
    let LocalIntent::Ambient {
        op: AmbientOp::Put {
            choice, surface, ..
        },
        ..
    } = &intent
    else {
        panic!("expected Put, got {intent:?}");
    };
    assert_eq!(choice.name, "globe");
    assert_eq!(surface, "shelf-left");
    ctx.record_intent(&intent, None, q.candidates.clone());
    listing.pieces.push(ListedPiece {
        id: "globe-2".into(),
        surface: "shelf-left".into(),
        shows: "globe".into(),
        zone: None,
        visible: true,
        drawn_now: true,
        sound: None,
    });

    // 3. "no, the other one" moves it to shelf-right.
    let Understood::Do(move_other) = understand("no, the other one", &listing, &ctx) else {
        panic!("expected Do after 'no, the other one'");
    };
    let LocalIntent::Ambient {
        op: AmbientOp::Move { piece, surface, .. },
        ..
    } = &move_other
    else {
        panic!("expected Move, got {move_other:?}");
    };
    assert_eq!(piece, "globe-2");
    assert_eq!(surface, "shelf-right");
    ctx.record_intent(&move_other, Some("shelf-left"), q.candidates);

    // 4. "put it back" moves it back to shelf-left.
    let Understood::Do(back) = understand("put it back", &listing, &ctx) else {
        panic!("expected Do after 'put it back'");
    };
    assert!(matches!(
        back,
        LocalIntent::Ambient { op: AmbientOp::Move { ref surface, .. }, .. } if surface == "shelf-left"
    ));

    // 4b. "move it up" and "take that down" disambiguate via ctx.last_surface even with 2 globes.
    ctx.record_intent(&back, Some("shelf-right"), Vec::new());
    let Understood::Do(up) = understand("move it up", &listing, &ctx) else {
        panic!("expected Do after 'move it up' with 2 globes");
    };
    assert!(matches!(
        up,
        LocalIntent::Ambient { op: AmbientOp::Move { ref piece, ref surface, .. }, .. }
            if piece == "globe-2" && surface == "shelf-left"
    ));
    let Understood::Do(rem) = understand("take that down", &listing, &ctx) else {
        panic!("expected Do after 'take that down'");
    };
    assert!(matches!(
        rem,
        LocalIntent::Ambient { op: AmbientOp::Remove { ref pieces }, .. }
            if pieces == &vec!["globe-2".to_string()]
    ));

    // 5. After 2 minutes, context expires so "move it up" is no longer bound to "it".
    ctx.age_override = Some(Duration::from_secs(121));
    assert!(!ctx.is_fresh());
    assert_eq!(
        understand("move it up", &listing, &ctx),
        Understood::NotMine
    );

    // 6. "yes" confirms a single-candidate open question.
    ctx.expire();
    let single_q = UnclearQuestion {
        message: "Put a globe on wall-left?".into(),
        candidates: vec!["wall-left".into()],
        question: Some(OpenQuestion {
            message: "Put a globe on wall-left?".into(),
            candidates: vec!["wall-left".into()],
            target: ClarifyTarget::Place,
            pending: PendingAction::Ambient {
                req: AmbientRequest::Put {
                    what: PieceWhat {
                        name: Some("globe".into()),
                        ..PieceWhat::default()
                    },
                    place: String::new(),
                    zone: None,
                },
                near_pin: false,
            },
        }),
    };
    ctx.set_question(&single_q);
    assert!(matches!(
        understand("yes", &listing, &ctx),
        Understood::Do(LocalIntent::Ambient { op: AmbientOp::Put { ref surface, .. }, .. }) if surface == "wall-left"
    ));
}

#[test]
fn typo_tolerance_strictness_and_friendly_fallback_with_ring_buffer() {
    let listing = test_listing();
    let ctx = TalkContext::default();

    // Short (<5 char) typos are NOT corrected.
    assert_eq!(
        understand("put a glob on the left wall", &listing, &ctx),
        Understood::NotMine
    );

    // Friendly capability / NotMine replies include 2 tailored room examples and zero raw error jargon.
    for v in 0..3 {
        let reply = not_mine_reply_varied(&listing, v);
        assert!(reply.contains("left wall") || reply.contains("globe"));
        assert!(reply.contains("Try:"));
        assert!(!reply.contains("ANTHROPIC") && !reply.contains("Error"));
        assert!(what_can_you_do_reply_varied(&listing, v).contains("Try:"));
    }

    // Local failed-phrase ring buffer keeps most recent MAX_FAILED_PHRASES in memory only.
    let mut log = FailedPhraseLog::new();
    for i in 0..(MAX_FAILED_PHRASES + 5) {
        log.record(&format!("unknown phrase {i}"));
    }
    assert_eq!(log.len(), MAX_FAILED_PHRASES);
    assert_eq!(log.recent()[0], "unknown phrase 5");
}
