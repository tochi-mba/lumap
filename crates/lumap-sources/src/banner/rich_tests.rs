//! The rich style: no dashes, the chip, the entrance, the plate, the cap, app colours and the
//! crossing that the glow keeps time with.

use super::layout::{self, Role, Strip};
use super::paint::{self, Entrance, Moment};
use super::tests::{look, notice, plain};
use super::*;
use crate::live_input::notice_colour::{from_srgb, hue_distance, lch};
use lumap_core::project::{BannerEntrance, BannerStyle};

/// Every dash that must never reach the wall.
const DASHES: [u32; 6] = [0x2012, 0x2013, 0x2014, 0x2015, 0x2212, 0x2e3a];

fn has_dash(s: &str) -> bool {
    s.chars().any(|c| DASHES.contains(&u32::from(c)))
}

fn said(app: &str, title: &str, body: &str) -> Notice {
    Notice {
        seq: 1,
        app: app.into(),
        title: title.into(),
        body: body.into(),
        picture: None,
    }
}

/// A string with the dash `code` in it, built so no dash is written in this file.
fn with_dash(code: u32, before: &str, after: &str) -> String {
    format!("{before}{}{after}", char::from_u32(code).unwrap())
}

#[test]
fn no_dash_is_ever_drawn() {
    let fonts = fonts().unwrap();
    let mut said_so = vec![
        said("Mail", "Hello", "there"),
        said("Mail", "Hello", ""),
        said("", "", "just the body"),
    ];
    for code in DASHES {
        said_so.push(said(
            &with_dash(code, "App", "x"),
            &with_dash(code, "Lunch ", " at noon"),
            &with_dash(code, "10", "12 people"),
        ));
    }
    for n in &said_so {
        for look in [look(), plain()] {
            for s in layout::drawn(&fonts, &look, n) {
                assert!(!has_dash(&s), "{s:?} from {n:?}");
            }
        }
        assert!(!has_dash(&words(n)));
    }
    assert_eq!(
        words(&said("Mail", "Hello", "there")),
        "Hello  \u{b7}  there"
    );
    assert_eq!(
        clean(&with_dash(0x2014, "Lunch ", " now")),
        "Lunch \u{b7} now"
    );
    assert_eq!(clean(&with_dash(0x2013, "10", "12")), "10-12");
    assert_eq!(clean(&with_dash(0x2014, "", " hi  there\n")), "hi there");
    // Rich: the chip's name, the title, the dot, the body.
    assert_eq!(
        layout::drawn(&fonts, &look(), &said("Mail", "Hello", "there")),
        ["MAIL", "Hello", "\u{b7}", "there"]
    );
}

/// The columns of `s` that are part `r` (the chip's, or a letter's).
fn columns(s: &Strip, r: Role) -> Vec<usize> {
    (0..s.text_w as usize)
        .filter(|x| s.role[*x] == r && (r == Role::App || s.glyph[*x] > 0))
        .collect()
}

#[test]
fn the_chip_holds_the_apps_name_at_sixty_percent() {
    let fonts = fonts().unwrap();
    let px = layout::letters_px();
    let cpx = px * layout::CHIP;
    let track = cpx * layout::CHIP_TRACK;
    let inner = layout::advance(&fonts.bold, cpx, track, "MAIL") - track;
    let chip_w = inner + 2.0 * layout::CHIP_PAD_X * cpx;
    let s = lay_out(&fonts, &look(), &said("Mail", "Hello", "there"));
    let app = columns(&s, Role::App);
    assert_eq!(app.first(), Some(&0));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let end = chip_w.ceil() as usize;
    assert_eq!(app.last(), Some(&(end - 1)), "the chip is {chip_w} wide");
    assert!(
        app.iter().all(|x| s.glyph[*x] == 0),
        "the chip rises as one"
    );
    // The title starts after the chip and its gap.
    let title = columns(&s, Role::Title);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let from = (chip_w + layout::CHIP_GAP * px).floor() as usize;
    assert_eq!(title.first(), Some(&from));
    // The chip's letters are smaller than the title's: 60 % of the size.
    assert!((cpx / px - 0.6).abs() < 1e-6);
    let tall = |cols: &[usize]| {
        let rows: Vec<usize> = (0..HEIGHT as usize)
            .filter(|y| cols.iter().any(|x| s.mask[y * s.text_w as usize + x] > 128))
            .collect();
        rows.last().unwrap() - rows.first().unwrap() + 1
    };
    let pill = layout::CAP * cpx + 2.0 * layout::CHIP_PAD_Y * cpx + layout::CHIP_STROKE;
    #[allow(clippy::cast_precision_loss)]
    let chip_tall = tall(&app) as f32;
    assert!((chip_tall - pill).abs() < 4.0, "{chip_tall} against {pill}");
    // Without a name there is no chip, and the line is as much narrower.
    let nameless = lay_out(&fonts, &look(), &said("", "Hello", "there"));
    assert!(columns(&nameless, Role::App).is_empty());
    #[allow(clippy::cast_precision_loss)]
    let narrower = (s.text_w - nameless.text_w) as f32;
    assert!((narrower - (chip_w + layout::CHIP_GAP * px)).abs() <= 1.0);
    // The body follows the title and a dot, in its own (regular) weight.
    let body = columns(&s, Role::Body);
    assert!(!columns(&s, Role::Sep).is_empty() && !body.is_empty());
    assert!(columns(&s, Role::Sep)[0] > *title.last().unwrap());
    let regular = layout::advance(&fonts.regular, px, 0.0, "there");
    let bold = layout::advance(&fonts.bold, px, 0.0, "there");
    assert!(regular < bold, "regular is narrower than semibold");
}

/// The moment `since` into pass `pass` with the strip's left edge at 40.
fn moment(since: f64, pass: u32) -> Moment {
    Moment {
        x: 40.0,
        fade: 1.0,
        age: since,
        since,
        pass,
        progress: 0.3,
    }
}

fn entrance(e: BannerEntrance) -> Look {
    let mut l = look();
    l.banner.entrance = e;
    l
}

#[test]
fn the_entrance_is_over_in_under_a_second_and_later_passes_simply_scroll() {
    const {
        assert!(ENTRANCE < 1.0);
        assert!(paint::RISE_STEP * 17.0 + paint::RISE_TIME <= ENTRANCE);
        assert!(paint::SWEEP_TIME <= ENTRANCE);
    };
    let fonts = fonts().unwrap();
    let n = said("Mail", "Hello", "there");
    let none = entrance(BannerEntrance::None);
    let s = lay_out(&fonts, &none, &n);
    let w = none.width();
    let frame = |l: &Look, m: &Moment| paint(&s, w, m, l).rgba;
    for e in [BannerEntrance::Sweep, BannerEntrance::Rise] {
        let l = entrance(e);
        // During it the band is not yet as it will be...
        for t in [0.05, 0.3, 0.6] {
            assert_ne!(
                frame(&l, &moment(t, 0)),
                frame(&none, &moment(t, 0)),
                "{e:?} {t}"
            );
        }
        // ...and from its end on it is exactly the plain scroll.
        for t in [ENTRANCE, ENTRANCE + 0.01, 1.5] {
            assert_eq!(
                frame(&l, &moment(t, 0)),
                frame(&none, &moment(t, 0)),
                "{e:?} {t}"
            );
        }
        // A later pass has no entrance.
        assert_eq!(frame(&l, &moment(0.3, 1)), frame(&none, &moment(0.3, 1)));
        let ent = Entrance::at(&l, &s, &moment(ENTRANCE, 0), w);
        assert!(ent.sweep().is_none() && (ent.line() - 1.0).abs() < f32::EPSILON);
        assert_eq!(ent.rise(40), (0, 1.0));
    }
    // The sweep hides what it has not reached and leaves the words behind it.
    let sweep = Entrance::at(&entrance(BannerEntrance::Sweep), &s, &moment(0.4, 0), w);
    let at = sweep.sweep().unwrap();
    assert!(sweep.reveal(at - 60.0) > 0.99 && sweep.reveal(at + 60.0) < 0.01);
    // Rising letters start low and one after another, the chip first.
    let rise = Entrance::at(&entrance(BannerEntrance::Rise), &s, &moment(0.02, 0), w);
    let (lift0, a0) = rise.rise(0);
    let (lift5, a5) = rise.rise(5);
    assert!(lift0 > 0 && lift0 <= paint::RISE_TRAVEL.round() as i64);
    assert!(lift5 >= lift0 && a5 < a0);
    // The underline is not there at first and drawn by the end.
    assert!(rise.line() < 0.01);
    // Plain has no entrance at all.
    let mut p = plain();
    p.banner.entrance = BannerEntrance::Rise;
    let ps = lay_out(&fonts, &p, &n);
    assert!(Entrance::at(&p, &ps, &moment(0.1, 0), w).sweep().is_none());
    assert_eq!(Entrance::at(&p, &ps, &moment(0.1, 0), w).rise(3), (0, 1.0));
}

/// The light a pixel throws on the wall, 0 to 1: its brightest channel times its alpha.
fn emitted(p: &[u8]) -> f32 {
    f32::from(p[0].max(p[1]).max(p[2])) / 255.0 * f32::from(p[3]) / 255.0
}

#[test]
fn the_plate_is_a_faint_wash_under_the_cap() {
    let fonts = fonts().unwrap();
    let l = look();
    let s = lay_out(&fonts, &l, &said("Teams", "Standup", "in five minutes"));
    let w = l.width();
    let mut rgba = vec![0u8; (w * HEIGHT * 4) as usize];
    for p in rgba.chunks_mut(4) {
        p[3] = 209; // the band's darkness
    }
    let e = Entrance::at(&l, &s, &Moment::still(0.0, 0.0), w);
    paint::plate(&mut rgba, w, &s, 0, 1.0, &e);
    let brightest = rgba.chunks(4).map(emitted).fold(0.0_f32, f32::max);
    assert!(
        (0.08..=0.12).contains(&brightest),
        "8 to 12 % of full light: {brightest}"
    );
    // Feathered: it comes up gently at its start rather than with an edge.
    let row = (HEIGHT / 2 * w) as usize;
    let at = |x: u32| emitted(&rgba[(row + x as usize) * 4..(row + x as usize) * 4 + 4]);
    let start = s.text_x.saturating_sub(10);
    assert!(at(start) < at(start + 40), "feathered");
    // In the accent's hue.
    let i = (row + (s.text_x + 100) as usize) * 4;
    let tint = [rgba[i], rgba[i + 1], rgba[i + 2]].map(|v| f32::from(v) / 255.0);
    let (_, _, plate_hue) = lch(from_srgb(tint));
    let (_, _, accent_hue) = lch(from_srgb(s.colours.accent));
    assert!(hue_distance(plate_hue, accent_hue) < 20.0);
    // Off, there is none.
    let mut off = l;
    off.banner.plate = false;
    let a = paint(&s, w, &Moment::still(0.0, 0.0), &l);
    let b = paint(&s, w, &Moment::still(0.0, 0.0), &off);
    assert_ne!(a.rgba, b.rgba);
}

#[test]
fn nothing_is_brighter_than_the_words_and_the_bright_lights_are_small() {
    let fonts = fonts().unwrap();
    let mut l = look();
    l.color = [0.7, 0.7, 0.7, 1.0];
    let top = (0.7_f32 * 255.0).round() as u8 + 1;
    let n = said("Discord", "Ana", "sent you a message");
    let blank = said("", "", "");
    for e in BannerEntrance::ALL {
        l.banner.entrance = e;
        let s = lay_out(&fonts, &l, &n);
        let lights = lay_out(&fonts, &l, &blank);
        for i in 0..60 {
            let t = f64::from(i) * 0.05;
            let m = Moment {
                x: 30.0,
                fade: 1.0,
                age: t,
                since: t,
                pass: u32::from(t > 1.5),
                progress: t / 3.0,
            };
            let f = paint(&s, l.width(), &m, &l);
            let most = f
                .rgba
                .chunks(4)
                .map(|p| p[0].max(p[1]).max(p[2]))
                .max()
                .unwrap();
            assert!(most <= top, "{most} over the words' {top} at {t} ({e:?})");
            // The effects alone (no words): the bright part is a tiny share of the band.
            let f = paint(&lights, l.width(), &m, &l);
            let bright = f.rgba.chunks(4).filter(|p| emitted(p) > 0.5).count();
            let share = bright as f32 / (f.width * f.height) as f32;
            assert!(share < 0.01, "{share} of the band is bright at {t} ({e:?})");
        }
    }
}

#[test]
fn each_app_has_its_own_steady_colour() {
    assert_eq!(app_colour("Mail"), app_colour(" mail "));
    assert_eq!(app_hue("Teams"), app_hue("TEAMS"));
    let apps = ["Mail", "Outlook", "Teams", "Slack", "Messages", "Discord"];
    for (i, a) in apps.iter().enumerate() {
        let (l, c, _) = lch(from_srgb(app_colour(a)));
        assert!((l - 0.8).abs() < 0.02, "{a}: lightness {l}");
        assert!(c > 0.06, "{a}: coloured, {c}");
        for b in &apps[i + 1..] {
            let d = hue_distance(app_hue(a), app_hue(b));
            assert!(d >= 29.0, "{a} and {b} only {d} degrees apart");
        }
    }
    assert_eq!(app_colour("  "), layout::APP, "no name: the amber");
    // With app colours off, every app takes the amber.
    let fonts = fonts().unwrap();
    let mut off = look();
    off.banner.app_colours = false;
    let s = lay_out(&fonts, &off, &said("Teams", "a", "b"));
    assert_eq!(s.colours.accent, layout::APP);
    let s = lay_out(&fonts, &look(), &said("Teams", "a", "b"));
    assert_eq!(s.colours.accent, app_colour("Teams"));
}

#[test]
fn the_crossing_is_exactly_the_drawn_strip() {
    let fonts = fonts().unwrap();
    for l in [look(), plain()] {
        let n = notice(None);
        let s = lay_out(&fonts, &l, &n);
        let pace = f64::from(l.speed) * f64::from(HEIGHT);
        let want = f64::from(l.width() + s.width) / pace;
        assert!((crossing(&l, Some(&fonts), &n) - want).abs() < 1e-12);
        // The last inked column is inside the strip, near its end.
        let last = (0..s.text_w as usize)
            .rev()
            .find(|x| (0..HEIGHT as usize).any(|y| s.mask[y * s.text_w as usize + x] > 0))
            .unwrap();
        let last = s.text_x as usize + last;
        assert!(last < s.width as usize);
        assert!(s.width as usize - last < 120, "little after the words");
        // At the crossing's end nothing of it is left on the band; a moment before, it is.
        let gone = paint(&s, l.width(), &Moment::still(-f64::from(s.width), 0.0), &l);
        assert!(gone
            .rgba
            .chunks(4)
            .all(|p| p[0] == 0 && p[1] == 0 && p[2] == 0));
        #[allow(clippy::cast_precision_loss)]
        let still = paint(&s, l.width(), &Moment::still(-(last as f64), 0.0), &l);
        assert!(still.rgba.chunks(4).any(|p| p[0] > 0));
    }
}

#[test]
fn plain_is_the_first_look_with_a_dot_for_the_dash() {
    let fonts = fonts().unwrap();
    let n = notice(None);
    let s = lay_out(&fonts, &plain(), &n);
    let px = layout::letters_px();
    // The first look's spacing: the name, 0.9 of the letters' size, the words, 1 more.
    let old = layout::advance(&fonts.bold, px, 0.0, "Mail")
        + px * 0.9
        + layout::advance(&fonts.bold, px, 0.0, "Hello  \u{b7}  there")
        + px;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let old = old.ceil() as u32;
    assert_eq!(s.width, old);
    assert_eq!(s.head, 0);
    assert!(s.underline.is_none() && !s.rich);
    assert_eq!(s.colours.app, layout::APP);
    assert_eq!(s.colours.title, [1.0; 3]);
    // No plate, no head, no glint: away from the letters the band is dark and clear of colour.
    let f = paint(&s, plain().width(), &Moment::still(200.0, 0.0), &plain());
    let row = (HEIGHT / 2 * f.width) as usize;
    for x in 0..190 {
        let i = (row + x) * 4;
        assert_eq!(&f.rgba[i..i + 3], &[0, 0, 0], "column {x}");
    }
    assert_eq!(BannerStyle::default(), BannerStyle::Rich);
}

#[test]
fn the_new_badge_fades_after_the_first_pass() {
    const { assert!(paint::DOT_HZ < 3.0) };
    let first = paint::dot_level(&moment(2.0, 0));
    let later = paint::dot_level(&moment(paint::DOT_FADE / 2.0, 1));
    let gone = paint::dot_level(&moment(paint::DOT_FADE, 1));
    assert!((first - 1.0).abs() < f32::EPSILON);
    assert!(later > 0.0 && later < 1.0);
    assert!(gone.abs() < f32::EPSILON);
    assert!(paint::dot_level(&moment(0.0, 2)).abs() < f32::EPSILON);
}
