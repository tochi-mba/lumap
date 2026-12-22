//! The banner's motion, pictures and plain style.

use super::layout::{self, Strip, PICTURE_GAP};
use super::*;
use crate::live_input::notice_pictures::Picture;
use lumap_core::project::BannerStyle;

pub(super) fn look() -> Look {
    Look {
        speed: 4.0,
        color: [1.0; 4],
        passes: 1,
        wide: 4.0,
        images: true,
        image_peak: 0.5,
        picture: PictureFrame::default(),
        banner: BannerLook::default(),
    }
}

/// The plain style, the banner's first look.
pub(super) fn plain() -> Look {
    let mut l = look();
    l.banner.style = BannerStyle::Plain;
    l
}

/// A made-up picture: `values` frames of one colour each, a tenth of a second apiece.
pub(super) fn picture_of(values: &[[u8; 3]], w: u32, h: u32) -> Picture {
    let frames: Vec<Arc<Frame>> = values
        .iter()
        .map(|v| Arc::new(Frame::solid(w, h, [v[0], v[1], v[2], 255])))
        .collect();
    let delays = vec![0.1; frames.len()];
    Picture::from_clip(crate::sequence::Clip::with_delays(frames, &delays))
}

/// A made-up grey picture.
fn picture(values: &[u8], w: u32, h: u32) -> Picture {
    let colours: Vec<[u8; 3]> = values.iter().map(|v| [*v; 3]).collect();
    picture_of(&colours, w, h)
}

pub(super) fn notice(picture: Option<Picture>) -> Notice {
    Notice {
        seq: 1,
        app: "Mail".into(),
        title: "Hello".into(),
        body: "there".into(),
        picture,
    }
}

/// The pixel at (`x`, the band's middle row).
pub(super) fn middle(f: &Frame, x: u32) -> [u8; 4] {
    let i = ((HEIGHT / 2 * f.width + x) * 4) as usize;
    [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2], f.rgba[i + 3]]
}

fn at(x: f64, age: f64) -> Moment {
    Moment::still(x, age)
}

/// The column at the middle of a strip's picture.
fn picture_middle(s: &Strip) -> u32 {
    let pic = s.picture.as_ref().unwrap().1.layout.picture;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let x = (pic.x + pic.w / 2.0) as u32 + s.head;
    x
}

#[test]
fn a_framed_picture_leads_the_words_and_the_crossing_waits_for_it() {
    let fonts = fonts().unwrap();
    let pic = picture(&[255], 300, 200);
    let with = notice(Some(pic.clone()));
    let bare = notice(None);
    for look in [look(), plain()] {
        let s = lay_out(&fonts, &look, &with);
        let words_only = lay_out(&fonts, &look, &bare);
        let framing = &s.picture.as_ref().unwrap().1;
        let outer = framing.layout.outer.unwrap();
        assert_eq!(
            s.text_x,
            s.head + framing.layout.width + PICTURE_GAP,
            "the head, then the picture, its frame and glow"
        );
        assert!(
            f64::from(framing.layout.width)
                >= f64::from(outer.w) + 2.0 * f64::from(framing.layout.glow),
            "the crossing counts the frame and its glow"
        );
        assert!(framing.layout.picture.h > 110.0, "most of the band");
        assert_eq!(s.width, words_only.width + s.text_x - words_only.text_x);
        let want = f64::from(look.width() + s.width) / (4.0 * f64::from(HEIGHT));
        assert!((crossing(&look, Some(&fonts), &with) - want).abs() < 1e-9);
        let longer = crossing(&look, Some(&fonts), &with) - crossing(&look, Some(&fonts), &bare);
        let picture_w = f64::from(s.text_x - s.head);
        assert!((longer - picture_w / (4.0 * f64::from(HEIGHT))).abs() < 1e-9);
        // Unframed drops the frame and its outer rect, and changes the crossing time.
        let mut bare_look = look;
        bare_look.picture.frame = false;
        let bare_strip = lay_out(&fonts, &bare_look, &with);
        assert!(bare_strip
            .picture
            .as_ref()
            .unwrap()
            .1
            .layout
            .outer
            .is_none());
        assert!(
            (crossing(&bare_look, Some(&fonts), &with) - crossing(&look, Some(&fonts), &with))
                .abs()
                > 1e-6
        );
    }
    // A white photo is held at the cap, and fades with the words.
    let s = lay_out(&fonts, &plain(), &with);
    let f = paint(&s, plain().width(), &at(0.0, 0.0), &plain());
    let px = middle(&f, picture_middle(&s));
    assert!(
        px[0] <= 130 && px[0] >= 124 && px[0] == px[2],
        "a white photo is held at the cap: {px:?}"
    );
    let faded = paint(
        &s,
        plain().width(),
        &Moment {
            fade: 0.25,
            ..at(0.0, 0.0)
        },
        &plain(),
    );
    assert!(middle(&faded, picture_middle(&s))[3] < middle(&f, picture_middle(&s))[3]);
}

#[test]
fn a_picture_keeps_its_own_colours_and_the_words_follow_its_frame() {
    let fonts = fonts().unwrap();
    let red = notice(Some(picture_of(&[[220, 30, 30]], 200, 160)));
    let mut amber = look();
    amber.color = [1.0, 0.5, 0.0, 1.0];
    amber.image_peak = 1.0;
    let s = lay_out(&fonts, &amber, &red);
    let f = paint(&s, amber.width(), &at(0.0, 0.0), &amber);
    let px = middle(&f, picture_middle(&s));
    assert!(
        px[0] > 180 && px[1] < 60 && px[2] < 60,
        "red, not tinted by the amber letters: {px:?}"
    );
    // The accent and the words are the frame's family, not amber nor the app's own colour.
    let framing = &s.picture.as_ref().unwrap().1;
    let (frame, words_rgb) = framing.letters().unwrap();
    assert_eq!(s.colours.accent, frame);
    assert!(
        words_rgb[2] > 0.5,
        "a cool tint, the complement of red: {words_rgb:?}"
    );
    let mut own = amber;
    own.picture.text_follows_frame = false;
    let s = lay_out(&fonts, &own, &red);
    assert_eq!(s.colours.accent, layout::scale(app_colour("Mail"), 1.0));
    let mut unframed = amber;
    unframed.picture.frame = false;
    let s = lay_out(&fonts, &unframed, &red);
    assert_eq!(
        s.colours.accent,
        layout::scale(app_colour("Mail"), 1.0),
        "no frame, no frame colour"
    );
}

#[test]
fn pictures_off_draw_none_and_take_no_time() {
    let fonts = fonts().unwrap();
    let mut off = plain();
    off.images = false;
    let with = notice(Some(picture(&[255], 160, 160)));
    let bare = notice(None);
    assert!(
        (crossing(&off, Some(&fonts), &with) - crossing(&off, Some(&fonts), &bare)).abs() < 1e-12
    );
    let s = lay_out(&fonts, &off, &with);
    assert_eq!(s.text_x, 0);
    assert!(s.picture.is_none());
    let words_only = lay_out(&fonts, &off, &bare);
    let a = paint(&s, off.width(), &at(0.0, 0.0), &off);
    let b = paint(&words_only, off.width(), &at(0.0, 0.0), &off);
    assert_eq!(a.rgba, b.rgba, "exactly as without a picture");
}

#[test]
fn a_gif_plays_as_it_goes_by() {
    let fonts = fonts().unwrap();
    let gif = notice(Some(picture(&[40, 250], 128, 128)));
    for look in [look(), plain()] {
        let s = lay_out(&fonts, &look, &gif);
        let x = picture_middle(&s);
        let first = middle(&paint(&s, look.width(), &at(0.0, 0.05), &look), x);
        let second = middle(&paint(&s, look.width(), &at(0.0, 0.15), &look), x);
        let again = middle(&paint(&s, look.width(), &at(0.0, 0.25), &look), x);
        assert!(second[0] > first[0], "{first:?} then {second:?}");
        assert_eq!(again, first, "and loops");
        // And it travels with the words: further on, it is further left.
        let still = paint(&s, look.width(), &at(0.0, 0.15), &look);
        // Moved on until column x shows the middle of the gap between picture and words.
        let gap = f64::from(s.text_x - PICTURE_GAP / 2) - f64::from(x);
        let moved = paint(&s, look.width(), &at(-gap, 0.15), &look);
        assert!(middle(&still, x)[0] > 100, "the picture is at its middle");
        assert!(middle(&moved, x)[0] < 40, "and then the gap after it");
    }
}

fn alpha_sum(f: &Frame) -> u64 {
    f.rgba.chunks(4).map(|p| u64::from(p[3])).sum()
}

#[test]
fn plain_words_are_laid_out_with_the_app_first() {
    let fonts = fonts().unwrap();
    let mail = notice(None);
    let s = lay_out(&fonts, &plain(), &mail);
    assert!(s.mask.iter().any(|v| *v > 200), "letters are drawn solid");
    let app_cols = s.role.iter().filter(|r| **r == layout::Role::App).count();
    assert!(app_cols > 0 && app_cols < s.text_w as usize);
    let mut nameless = notice(None);
    nameless.app = String::new();
    let bare = lay_out(&fonts, &plain(), &nameless);
    assert!(bare.role.iter().all(|r| *r != layout::Role::App));
    assert!(bare.width < s.width);
    // The app's name is amber and the words the letters' own colour, as the banner first was.
    let row = (HEIGHT / 2 * s.text_w) as usize;
    let x = (0..s.text_w)
        .find(|x| s.role[*x as usize] == layout::Role::App && s.mask[row + *x as usize] == 255)
        .unwrap();
    let p = middle(&paint(&s, plain().width(), &at(0.0, 0.0), &plain()), x);
    assert_eq!([p[0], p[1], p[2]], [255, 184, 77], "amber app name");
}

#[test]
fn a_crossing_is_the_band_and_the_strip_at_the_speed() {
    let fonts = fonts().unwrap();
    let n = notice(None);
    for look in [look(), plain()] {
        let strip = lay_out(&fonts, &look, &n);
        let want = f64::from(look.width() + strip.width) / (4.0 * f64::from(HEIGHT));
        assert!((crossing(&look, Some(&fonts), &n) - want).abs() < 1e-9);
        assert!(crossing(&look, None, &n) > 0.0);
    }
}

#[test]
fn a_notice_scrolls_across_once_and_the_band_goes_clear() {
    let mut b = BannerSource::new(look());
    let first = b.frame(0.0).unwrap();
    assert_eq!(alpha_sum(&first), 0, "nothing new: clear");
    notices::push("Test", "A long enough line to see", "and some more");
    let start = b.frame(10.0).unwrap();
    let mid = b.frame(11.0).unwrap();
    assert!(alpha_sum(&mid) > alpha_sum(&start), "the band fades in");
    // Long after it has gone by, the banner is clear again.
    let end = b.frame(400.0).unwrap();
    assert_eq!(alpha_sum(&end), 0);
    assert!(b.showing.is_none());
}

#[test]
fn what_is_taken_off_the_walls_does_not_finish_its_way_across() {
    let mut b = BannerSource::new(look());
    b.show_next(notice(None));
    b.show_next(notice(None));
    let _ = b.frame(10.0).unwrap();
    assert!(b.showing.is_some() && !b.waiting.is_empty());
    let gone = b.gone + 1;
    b.drop_up_to(gone);
    assert!(b.showing.is_none() && b.waiting.is_empty());
    assert!(b.seen >= gone, "nor does it come back from the log");
    // The same news again takes nothing more down.
    b.show_next(notice(None));
    b.drop_up_to(gone);
    assert_eq!(b.waiting.len(), 1);
}

#[test]
fn only_a_name_is_drawn_when_only_a_name_is_sent() {
    let fonts = fonts().unwrap();
    let mut n = notice(None);
    n.app = "Signal".into();
    n.title.clear();
    n.body.clear();
    for look in [look(), plain()] {
        let drawn = layout::drawn(&fonts, &look, &n).join("");
        assert_eq!(drawn.trim().to_lowercase(), "signal");
    }
}

#[test]
fn the_look_follows_the_source_kind() {
    let kind = SourceKind::Notifications {
        speed: 1.5,
        color: [0.5; 4],
        passes: 3,
        wide: 12.0,
        images: false,
        image_peak: 0.3,
        picture: PictureFrame::default(),
        banner: BannerLook {
            style: BannerStyle::Plain,
            ..BannerLook::default()
        },
    };
    let mut b = BannerSource::new(look());
    b.configure(&kind);
    assert_eq!(b.look, Look::of(&kind).unwrap());
    assert_eq!(b.look.banner.style, BannerStyle::Plain);
    assert_eq!(
        b.frame(0.0).unwrap().width,
        HEIGHT * 12,
        "the band takes its new shape"
    );
    assert!(Look::of(&SourceKind::Solid { color: [1.0; 4] }).is_none());
}
