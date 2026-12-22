use super::*;
use std::collections::BTreeSet;

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

const BEAMER: &str = r"\\.\DISPLAY2";
const DESK: &str = r"\\.\DISPLAY3";

fn started() -> FirstLight {
    FirstLight::begin(&names(&[BEAMER])).0
}

/// On the page that asks for the camera.
fn at_look() -> FirstLight {
    let mut f = started();
    assert_eq!(f.press(Press::Glows), []);
    assert_eq!(f.page(), Page::Look);
    f
}

fn looking() -> FirstLight {
    let mut f = at_look();
    assert_eq!(f.press(Press::Look), [Do::Look]);
    assert_eq!(f.page(), Page::Looking);
    f
}

fn at_pick() -> FirstLight {
    let mut f = looking();
    let todo = f.looking(Eye::Ready, Instant::now());
    assert_eq!(todo, [Do::Wear(f.pieces()[0], None), Do::Save]);
    assert_eq!(f.page(), Page::Pick);
    f.saved("a.lumap.toml".into());
    f
}

fn door() -> Thing {
    Thing {
        projector: "projector-1".into(),
        index: 0,
        name: "Door".into(),
    }
}

/// A run that stands on `page`, got there by pressing.
fn on(page: Page) -> FirstLight {
    let now = Instant::now();
    let f = match page {
        Page::Plug => FirstLight::begin(&[]).0,
        Page::Which => FirstLight::begin(&names(&[BEAMER, DESK])).0,
        Page::Glow => started(),
        Page::NoLight => {
            let mut f = started();
            f.press(Press::NoLight);
            f
        }
        Page::Look => at_look(),
        Page::Looking => looking(),
        Page::NotSeen => {
            let mut f = looking();
            f.looking(Eye::NotSeen, now);
            f
        }
        Page::Failed => {
            let mut f = looking();
            f.looking(Eye::Failed("The camera was unplugged.".into()), now);
            f
        }
        Page::Fit => {
            let mut f = at_look();
            f.press(Press::NoCamera);
            f
        }
        Page::Pick => at_pick(),
        Page::Kept => {
            let mut f = at_pick();
            f.press(Press::Keep);
            f.saved("a.lumap.toml".into());
            f
        }
    };
    assert_eq!(f.page(), page);
    f
}

#[test]
fn from_the_light_to_a_saved_show_is_four_presses() {
    let (mut f, todo) = FirstLight::begin(&names(&[BEAMER]));
    // The wall glows the moment it begins.
    assert_eq!(todo, [Do::Light(names(&[BEAMER]))]);
    assert_eq!(f.page(), Page::Glow);
    let now = Instant::now();
    f.press(Press::Glows);
    f.press(Press::Look);
    for eye in [
        Eye::Waking(None),
        Eye::Choosing(0.4),
        Eye::Reading(0.5, None),
        Eye::Thinking,
        Eye::Showing,
    ] {
        assert_eq!(f.looking(eye.clone(), now), []);
        assert_eq!((f.page(), f.eye()), (Page::Looking, &eye));
    }
    // Something plays, and is saved, before anybody picks.
    let todo = f.looking(Eye::Ready, now);
    assert_eq!(
        todo,
        [Do::Wear(Piece::Look("Northern lights"), None), Do::Save]
    );
    f.saved("wall.lumap.toml".into());
    assert_eq!(f.page(), Page::Pick, "saving by itself is no answer");
    assert_eq!(f.press(Press::Keep), [Do::Save]);
    assert_eq!(f.page(), Page::Pick, "it is not kept before it is saved");
    f.saved("wall.lumap.toml".into());
    assert_eq!(f.page(), Page::Kept);
    assert_eq!(f.press(Press::Open), [Do::Open]);
}

#[test]
fn every_page_has_a_way_out_and_help() {
    for page in Page::ALL {
        let mut f = on(page);
        assert_eq!(f.press(Press::NotNow), [Do::Leave], "{page:?}");
        let mut f = on(page);
        assert!(!f.help());
        f.press(Press::Help);
        assert!(f.help(), "{page:?}");
        // Escape shuts the help first, and only then goes anywhere.
        assert_eq!(f.press(Press::Escape), [], "{page:?}");
        assert_eq!((f.page(), f.help()), (page, false));
    }
}

#[test]
fn escape_again_and_again_always_ends_it() {
    for page in Page::ALL {
        let mut f = on(page);
        let mut seen = BTreeSet::new();
        for step in 0.. {
            assert!(step < 8, "{page:?} went round: {seen:?}");
            seen.insert(format!("{:?}", f.page()));
            if f.press(Press::Escape) == [Do::Leave] {
                break;
            }
        }
    }
}

#[test]
fn back_goes_to_the_question_before_and_gives_the_wall_back() {
    let mut f = on(Page::Looking);
    assert_eq!(f.press(Press::Back), [Do::StopLooking]);
    assert_eq!(f.page(), Page::Look);
    assert_eq!(f.press(Press::Back), []);
    assert_eq!(f.page(), Page::Glow);
    assert!(!f.can_go_back());
    assert_eq!(f.press(Press::Back), []);
    assert_eq!(f.page(), Page::Glow, "the first page stays");

    let mut f = on(Page::Kept);
    f.press(Press::Back);
    assert_eq!(f.page(), Page::Pick);
    f.press(Press::Back);
    assert_eq!(f.page(), Page::Look, "never the page that only waits");

    let mut f = on(Page::Fit);
    f.press(Press::Back);
    assert_eq!(f.page(), Page::Look);
}

#[test]
fn a_press_for_another_page_does_nothing() {
    let presses = [
        Press::Glows,
        Press::NoLight,
        Press::Display("nowhere".into()),
        Press::Every,
        Press::OtherDisplay,
        Press::Practice,
        Press::Look,
        Press::NoCamera,
        Press::GoodEnough,
        Press::Fits,
        Press::Play(0),
        Press::On(Some(door())),
        Press::Keep,
        Press::SaveElsewhere,
        Press::Open,
    ];
    let answers = |page: Page| -> Vec<Press> {
        presses
            .iter()
            .filter(|p| {
                let mut f = on(page);
                let before = f.clone();
                let todo = f.press((*p).clone());
                !(todo.is_empty() && f == before)
            })
            .cloned()
            .collect()
    };
    assert_eq!(answers(Page::Plug), [Press::Practice]);
    assert_eq!(answers(Page::Which), [Press::Every]);
    assert_eq!(answers(Page::Glow), [Press::Glows, Press::NoLight]);
    assert_eq!(answers(Page::NoLight), [Press::Glows]);
    assert_eq!(answers(Page::Look), [Press::Look, Press::NoCamera]);
    assert_eq!(answers(Page::Looking), [Press::NoCamera]);
    assert_eq!(answers(Page::NotSeen), [Press::Look, Press::NoCamera]);
    assert_eq!(answers(Page::Failed), [Press::Look, Press::NoCamera]);
    assert_eq!(answers(Page::Fit), [Press::Fits]);
    let pick = [Press::Play(0), Press::On(Some(door())), Press::Keep];
    assert_eq!(answers(Page::Pick), pick);
    assert_eq!(answers(Page::Kept), [Press::Open]);
}

#[test]
fn without_a_projector_it_waits_for_one_and_goes_on_by_itself() {
    let (mut f, todo) = FirstLight::begin(&[]);
    assert_eq!((f.page(), todo), (Page::Plug, vec![]));
    assert_eq!(f.displays(&[]), []);
    assert_eq!(f.displays(&names(&[BEAMER])), [Do::Light(names(&[BEAMER]))]);
    assert_eq!(f.page(), Page::Glow);
}

#[test]
fn the_practice_wall_goes_straight_to_something_nice() {
    let mut f = on(Page::Plug);
    let todo = f.press(Press::Practice);
    let first = Piece::Look("Northern lights");
    assert_eq!(todo, [Do::Practice, Do::Wear(first, None), Do::Save]);
    assert_eq!(f.page(), Page::Pick);
    assert!(f.practice() && !f.lost());
    // No room is known, so nothing that plays with one is offered.
    assert!(f.pieces().iter().all(|p| matches!(p, Piece::Look(_))));
    // A projector that comes now is offered, never taken by itself.
    assert_eq!(f.displays(&names(&[BEAMER])), []);
    assert_eq!(f.page(), Page::Pick);
    let todo = f.press(Press::Display(BEAMER.into()));
    assert_eq!(todo, [Do::Light(names(&[BEAMER]))]);
    assert_eq!((f.page(), f.practice()), (Page::Glow, false));
}

#[test]
fn with_several_displays_somebody_says_which_and_nothing_opens_before() {
    let (mut f, todo) = FirstLight::begin(&names(&[BEAMER, DESK]));
    assert_eq!((f.page(), todo), (Page::Which, vec![]));
    let todo = f.press(Press::Display(DESK.into()));
    assert_eq!(todo, [Do::Light(names(&[DESK]))]);
    // The wrong one: another is a page back, or behind "No light on my wall".
    f.press(Press::NoLight);
    assert!(f.has_other_display());
    f.press(Press::OtherDisplay);
    assert_eq!(f.page(), Page::Which);
    let todo = f.press(Press::Display(BEAMER.into()));
    assert_eq!(todo, [Do::Light(names(&[BEAMER]))]);
    f.press(Press::Back);
    assert_eq!(f.page(), Page::Which);
    // With only the one there is no other to try.
    assert!(!on(Page::NoLight).has_other_display());
}

#[test]
fn several_projectors_are_all_lit_and_skip_the_corners() {
    let mut f = on(Page::Which);
    let every = names(&[BEAMER, DESK]);
    assert_eq!(f.press(Press::Every), [Do::Light(every)]);
    f.press(Press::Glows);
    let todo = f.press(Press::NoCamera);
    assert_eq!(f.page(), Page::Pick);
    assert_eq!(todo.last(), Some(&Do::Save));
}

#[test]
fn a_projector_that_goes_away_is_waited_for() {
    for (page, back, stops) in [
        (Page::Glow, Page::Glow, false),
        (Page::Look, Page::Look, false),
        (Page::Looking, Page::Look, true),
        (Page::Fit, Page::Fit, false),
    ] {
        let mut f = on(page);
        let todo = f.displays(&[]);
        assert_eq!(todo == [Do::StopLooking], stops, "{page:?}");
        assert_eq!(f.page(), Page::Plug);
        assert!(f.lost());
        // Back again: the same show glows on it, so no new one is made.
        assert_eq!(f.displays(&names(&[BEAMER])), []);
        assert_eq!(f.page(), back, "{page:?}");
        assert!(!f.lost());
    }
    // Another one comes instead: a new show for it.
    let mut f = on(Page::Look);
    f.displays(&[]);
    assert_eq!(f.displays(&names(&[DESK])), [Do::Light(names(&[DESK]))]);
    // What is saved already stays where it is, and says that the wall is dark.
    let mut f = on(Page::Pick);
    assert_eq!(f.displays(&[]), []);
    assert_eq!(f.page(), Page::Pick);
    assert!(f.lost());
    // The one display that is left can be tried.
    let mut f = on(Page::Which);
    f.press(Press::Display(BEAMER.into()));
    f.displays(&names(&[DESK]));
    assert_eq!(f.page(), Page::Plug);
    f.press(Press::OtherDisplay);
    assert_eq!(f.page(), Page::Which);
    f.displays(&[]);
    assert_eq!(f.page(), Page::Plug);
}

#[test]
fn a_camera_that_does_not_see_the_light_can_look_again_or_be_left_out() {
    let mut f = on(Page::NotSeen);
    assert_eq!(f.press(Press::Look), [Do::Look]);
    assert_eq!((f.page(), f.eye()), (Page::Looking, &Eye::Idle));
    f.looking(Eye::NotSeen, Instant::now());
    assert_eq!(f.press(Press::NoCamera), [Do::StopLooking]);
    assert_eq!(f.page(), Page::Fit);
    let todo = f.press(Press::Fits);
    assert_eq!(todo.last(), Some(&Do::Save));
    assert!(!f.known());
}

#[test]
fn a_look_that_fails_says_why_and_the_last_page_still_works() {
    let mut f = on(Page::Failed);
    let why = Eye::Failed("The camera was unplugged.".into());
    assert_eq!(f.eye(), &why);
    f.press(Press::NoCamera);
    f.press(Press::Fits);
    assert_eq!(f.page(), Page::Pick);
    assert!(f.pieces().iter().all(|p| matches!(p, Piece::Look(_))));
}

#[test]
fn a_look_that_ends_without_a_word_is_said_but_a_short_gap_is_not() {
    let mut f = on(Page::Looking);
    let now = Instant::now();
    f.looking(Eye::Idle, now);
    f.looking(Eye::Idle, now + QUIET / 2);
    f.looking(Eye::Reading(0.1, None), now + QUIET);
    f.looking(Eye::Idle, now + QUIET);
    assert_eq!(f.page(), Page::Looking);
    f.looking(Eye::Idle, now + QUIET * 2);
    assert_eq!(f.page(), Page::Failed);
    assert_eq!(f.eye(), &Eye::Failed(STOPPED.into()));
}

#[test]
fn a_camera_that_stands_well_enough_is_taken_and_a_blind_one_never() {
    let turn = |blind| Eye::Turn {
        advice: "Turn it a little to the left.".into(),
        blind,
    };
    let now = Instant::now();
    let mut f = on(Page::Looking);
    f.looking(turn(false), now);
    assert_eq!(f.press(Press::GoodEnough), [Do::TakeAsIs]);
    f.looking(turn(true), now);
    assert_eq!(f.press(Press::GoodEnough), []);
    f.looking(Eye::Reading(0.5, None), now);
    assert_eq!(f.press(Press::GoodEnough), []);
}

#[test]
fn news_of_a_look_that_was_left_changes_nothing() {
    let mut f = on(Page::Looking);
    f.press(Press::Back);
    let before = f.clone();
    assert_eq!(f.looking(Eye::Ready, Instant::now()), []);
    assert_eq!(f, before);
}

#[test]
fn every_piece_plays_and_is_saved_as_it_is_pressed() {
    let mut f = at_pick();
    for i in 0..f.pieces().len() {
        let todo = f.press(Press::Play(i));
        assert_eq!(todo, [Do::Wear(f.pieces()[i], None), Do::Save]);
        assert_eq!(f.playing(), i);
    }
    assert_eq!(f.press(Press::Play(6)), []);
}

#[test]
fn what_needs_the_whole_wall_gives_way_on_one_thing() {
    let mut f = at_pick();
    f.press(Press::Play(1));
    assert!(matches!(f.pieces()[1], Piece::Room(_)));
    let todo = f.press(Press::On(Some(door())));
    let lights = Piece::Look("Northern lights");
    assert_eq!(todo[0], Do::Wear(lights, Some(door())));
    assert_eq!(f.playing(), 0);
    // A look goes along from the wall to the thing and back.
    f.press(Press::Play(5));
    let todo = f.press(Press::On(None));
    assert_eq!(todo[0], Do::Wear(Piece::Look("Campfire"), None));
}

#[test]
fn a_show_that_cannot_be_saved_says_so_and_can_go_elsewhere() {
    let mut f = at_pick();
    f.press(Press::Keep);
    f.not_saved("The disk is full.");
    assert_eq!(
        (f.page(), f.trouble()),
        (Page::Pick, Some("The disk is full."))
    );
    // Trying again is the same button; another folder is offered only now.
    assert_eq!(f.press(Press::Keep), [Do::Save]);
    f.not_saved("The disk is full.");
    assert_eq!(f.press(Press::SaveElsewhere), [Do::SaveElsewhere]);
    f.saved("elsewhere.lumap.toml".into());
    assert_eq!((f.page(), f.trouble()), (Page::Kept, None));
    assert_eq!(f.file(), Some(Path::new("elsewhere.lumap.toml")));
}

#[test]
fn a_run_closed_in_the_middle_goes_on_with_what_was_saved() {
    let file = PathBuf::from("Living room, 15 December.lumap.toml");
    let free = names(&[BEAMER]);
    let f = FirstLight::again(&free, file.clone(), free.clone(), true);
    assert_eq!((f.page(), f.file()), (Page::Pick, Some(file.as_path())));
    assert!(!f.practice() && f.known() && !f.lost() && !f.can_go_back());
    let practice = FirstLight::again(&[], file, vec![], false);
    assert!(practice.practice());
    let mut f = f;
    f.resume(Piece::Look("Campfire"), Some(door()));
    assert_eq!(f.pieces()[f.playing()], Piece::Look("Campfire"));
    assert_eq!(f.on(), Some(&door()));
}

#[test]
fn the_steps_only_go_forward_along_the_way() {
    let way = [
        Page::Glow,
        Page::Look,
        Page::Looking,
        Page::Pick,
        Page::Kept,
    ];
    let steps: Vec<usize> = way.iter().map(|p| p.step()).collect();
    assert_eq!(steps, [0, 1, 1, 2, 3]);
}

#[test]
fn a_camera_that_was_turned_is_asked_again() {
    let mut f = looking();
    assert_eq!(f.press(Press::Look), [], "it looks already");
    for blind in [false, true] {
        let advice = "Turn it left.".to_string();
        f.looking(Eye::Turn { advice, blind }, Instant::now());
        assert_eq!(f.press(Press::Look), [Do::CheckAgain]);
        assert_eq!(f.page(), Page::Looking);
    }
}
