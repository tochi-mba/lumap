//! Driven the way a projector window is: a show with a source on the wall, `output_scene` asked
//! for every picture, and the flashes counted on the pixels that come out.
use super::*;
use lumap_core::project::demo_project;
use lumap_render::software;
use lumap_sources::{Frame, StaticSource};

const RATE: usize = 60;

/// A show whose every surface shows one picture that the test changes.
fn show() -> Editor {
    let mut p = demo_project();
    for o in &mut p.outputs {
        (o.width, o.height) = (64, 36);
        o.blend = lumap_core::blend::EdgeBlend::none();
    }
    for s in &mut p.surfaces {
        s.source = "picture".into();
        (s.opacity, s.level) = (1.0, 1.0);
        s.masks.clear();
    }
    Editor::new(p, None)
}

fn put(e: &mut Editor, grey: u8) {
    let frame = Arc::new(Frame::solid(4, 4, [grey, grey, grey, 255]));
    e.sources
        .insert("picture".into(), Box::new(StaticSource(frame)));
    e.sources.poll();
    e.invalidate_frame_scenes();
}

/// The brightest pixel shown on `output` at `now`.
fn wall(e: &mut Editor, output: &str, now: f64) -> u8 {
    e.stage.limits.fixed_now = Some(now);
    let scene = e.output_scene(output).unwrap();
    let seen = software::render_at(&scene, 16, 9);
    seen.pixels().map(|p| p.0[1]).max().unwrap()
}

/// The most flashes in a second: the changes between dark and more than a tenth of full light (89
/// of 255), two to a flash.
fn flashes(levels: &[u8]) -> usize {
    let count = |second: &[u8]| {
        let lit: Vec<bool> = second.iter().map(|v| *v >= 89).collect();
        lit.windows(2).filter(|w| w[0] != w[1]).count() / 2
    };
    levels.windows(RATE).map(count).max().unwrap()
}

/// Fifteen flashes a second: two pictures of white, two of black.
fn strobe(i: usize) -> u8 {
    if i % 4 < 2 {
        255
    } else {
        0
    }
}

#[test]
fn a_strobe_of_fifteen_a_second_reaches_the_projector_as_three_at_most() {
    let mut e = show();
    e.status.clear();
    let raw: Vec<u8> = (0..RATE * 4).map(strobe).collect();
    assert!(flashes(&raw) >= 14, "the count sees a strobe");
    let mut seen = Vec::new();
    for (i, grey) in raw.iter().enumerate() {
        put(&mut e, *grey);
        seen.push(wall(&mut e, "left", i as f64 / RATE as f64));
    }
    assert!((1..=3).contains(&flashes(&seen)), "{}", flashes(&seen));
    assert_eq!(flashes(&seen[RATE * 2..]), 0, "and then held steady");
    assert_eq!(e.status, SOFTENED);
}

#[test]
fn flashes_laid_over_a_still_picture_by_anything_else_are_held_too() {
    let mut e = show();
    put(&mut e, 0);
    let mut seen = Vec::new();
    for i in 0..RATE * 3 {
        // As a rule or a game lights a wall: a draw added to the scene, not a source.
        let scene = crate::helpers::scene_for(&mut e, "left").unwrap();
        let mut lit = (*scene).clone();
        if i % 6 < 3 {
            let project = e.project.clone();
            lit.add_flash(&project, "wall-left", [255; 3], 1.0, 4, &mut e.mask_cache);
        }
        e.stage.limits.fixed_now = Some(i as f64 / RATE as f64);
        let held = e.limited("left", Arc::new(lit));
        let px = software::render_at(&held, 16, 9);
        seen.push(px.pixels().map(|p| p.0[1]).max().unwrap());
    }
    assert!((1..=3).contains(&flashes(&seen)), "{}", flashes(&seen));
}

#[test]
fn a_held_wall_and_a_calm_one_are_the_very_picture_asked_for() {
    let mut e = show();
    put(&mut e, 120);
    e.stage.limits.fixed_now = Some(0.0);
    let asked = crate::helpers::scene_for(&mut e, "left").unwrap();
    let shown = e.output_scene("left").unwrap();
    assert!(shown.post == asked.post && shown.same_draws(&asked));
    e.set_wall_held(true);
    let (first, again) = (e.output_scene("left").unwrap(), e.output_scene("left"));
    assert!(Arc::ptr_eq(&first, &again.unwrap()), "nothing is copied");
}

#[test]
fn blackout_is_black_at_once_while_a_strobe_is_held() {
    let mut e = show();
    for i in 0..RATE {
        put(&mut e, strobe(i));
        wall(&mut e, "left", i as f64 / RATE as f64);
    }
    e.project.blackout = true;
    put(&mut e, 255);
    assert_eq!(wall(&mut e, "left", 1.01), 0);
    e.project.blackout = false;
    put(&mut e, 255);
    assert!(wall(&mut e, "left", 1.03) < 89, "still held after it");
}

#[test]
fn one_projector_flashing_does_not_dim_the_other() {
    let mut e = show();
    for i in 0..RATE {
        let t = i as f64 / RATE as f64;
        put(&mut e, strobe(i));
        wall(&mut e, "left", t);
        put(&mut e, 200);
        assert!(wall(&mut e, "right", t) >= 199);
    }
}

#[test]
fn white_is_held_until_the_owner_lifts_it_and_that_lifts_no_flash() {
    let mut e = show();
    put(&mut e, 255);
    assert!((190..=217).contains(&wall(&mut e, "right", 0.0)));
    e.stage.limits.full_white = true;
    let mut seen = Vec::new();
    for i in 0..RATE * 3 {
        put(&mut e, 255);
        seen.push(wall(&mut e, "right", 1.0 + i as f64 / RATE as f64));
    }
    assert_eq!(seen.last(), Some(&255));
    let mut seen = Vec::new();
    for i in 0..RATE * 3 {
        put(&mut e, strobe(i));
        seen.push(wall(&mut e, "right", 10.0 + i as f64 / RATE as f64));
    }
    assert!((1..=3).contains(&flashes(&seen)));
}

#[test]
fn an_outputs_own_contrast_is_judged_as_the_projector_gets_it() {
    // Five changes a second, each under a tenth of full light until the output's contrast
    // makes them a flash.
    let run = |contrast: f64| {
        let mut e = show();
        for o in &mut e.project.outputs {
            o.color.contrast = contrast;
        }
        e.status.clear();
        let mut seen = Vec::new();
        for i in 0..RATE * 3 {
            put(&mut e, if i % 12 < 6 { 138 } else { 118 });
            seen.push(wall(&mut e, "left", i as f64 / RATE as f64));
        }
        (seen, e.status)
    };
    let (plain, said) = run(1.0);
    assert!(plain.iter().all(|v| *v >= 117) && said.is_empty());
    let (strong, said) = run(4.0);
    assert_eq!(said, SOFTENED);
    let after = &strong[RATE..];
    let light = |v: Option<&u8>| software::to_light(f64::from(*v.unwrap()) / 255.0);
    let (low, high) = (light(after.iter().min()), light(after.iter().max()));
    assert!(high - low < 0.1, "a tenth to flash by: {low} to {high}");
}

#[test]
fn a_picture_and_a_flash_each_slow_enough_are_held_for_their_sum() {
    let run = |picture: bool, flash: bool| {
        let mut e = show();
        let mut seen = Vec::new();
        for i in 0..RATE * 3 {
            put(&mut e, if picture && i % 24 < 6 { 255 } else { 0 });
            let scene = crate::helpers::scene_for(&mut e, "left").unwrap();
            let mut lit = (*scene).clone();
            if flash && (i + 12) % 24 < 6 {
                let project = e.project.clone();
                lit.add_flash(&project, "wall-left", [255; 3], 1.0, 4, &mut e.mask_cache);
            }
            e.stage.limits.fixed_now = Some(i as f64 / RATE as f64);
            e.stage.limits.full_white = true;
            let held = e.limited("left", Arc::new(lit));
            let px = software::render_at(&held, 16, 9);
            seen.push(px.pixels().map(|p| p.0[1]).max().unwrap());
        }
        seen
    };
    for alone in [run(true, false), run(false, true)] {
        assert!((2..=3).contains(&flashes(&alone)));
        assert_eq!(alone.iter().max(), Some(&255), "one alone is left as it is");
        assert_eq!(alone[RATE * 2..].iter().max(), Some(&255));
    }
    let both = run(true, true);
    assert!((1..=3).contains(&flashes(&both)), "{}", flashes(&both));
    assert_eq!(flashes(&both[RATE * 2..]), 0);
}

/// The light of each of 8 by 8 places of `scene` as it is drawn.
fn places(scene: &Scene) -> Vec<f64> {
    let seen = software::render_at(scene, 32, 32);
    let mut lit = vec![0.0; 64];
    for (x, y, p) in seen.enumerate_pixels() {
        let [r, g, b] = [0, 1, 2].map(|k| software::to_light(f64::from(p.0[k]) / 255.0));
        lit[(y / 4 * 8 + x / 4) as usize] += (0.2126 * r + 0.7152 * g + 0.0722 * b) / 16.0;
    }
    lit
}

/// The most places that go up by a tenth of full light and down again more than three times in
/// the same second. `pictures` holds the places of each picture, `rate` of them a second.
fn places_over(pictures: &[Vec<f64>], rate: usize) -> usize {
    let over = |second: &[Vec<f64>], place: usize| {
        let (mut end, mut up, mut n) = (second[0][place], false, 0);
        for v in second.iter().map(|p| p[place]) {
            if up && end - v >= 0.1 {
                (up, end, n) = (false, v, n + 1);
            } else if !up && v - end >= 0.1 {
                (up, end) = (true, v);
            }
            end = if up { end.max(v) } else { end.min(v) };
        }
        n > 3
    };
    let count = |second: &[Vec<f64>]| (0..64).filter(|p| over(second, *p)).count();
    pictures.windows(rate).map(count).max().unwrap()
}

#[test]
#[allow(clippy::print_stderr)]
fn bright_looks_driven_by_a_hostile_pulse_on_every_picture_are_held() {
    use lumap_core::project::{GeneratorKind as K, SourceKind};
    const PICTURES: usize = 30;
    let mut hostile = 0;
    for kind in [
        K::SteppingFeet,
        K::Hearts,
        K::Fire,
        K::Aurora,
        K::Candle,
        K::Bricks,
    ] {
        let mut p = demo_project();
        p.outputs[0].blend = lumap_core::blend::EdgeBlend::none();
        let mut look = lumap_core::looks::defaults_for(kind);
        if let SourceKind::Generator { audio_reactive, .. } = &mut look {
            *audio_reactive = true;
        }
        let shown = p.surfaces[0].source.clone();
        p.sources.iter_mut().find(|s| s.id == shown).unwrap().kind = look;
        let mut e = Editor::new(p, None);
        let (mut asked, mut held) = (Vec::new(), Vec::new());
        for i in 0..PICTURES * 2 {
            let t = i as f64 / PICTURES as f64;
            // Full sound, and a beat on every other picture.
            e.sources.set_audio_pulse(lumap_sources::AudioPulse {
                env: 1.0,
                bass: 1.0,
                beat_phase: 0.0,
                beat_hit: (i % 2) as f32,
            });
            e.sources.poll_at(t);
            e.invalidate_frame_scenes();
            asked.push(places(&crate::helpers::scene_for(&mut e, "left").unwrap()));
            e.stage.limits.fixed_now = Some(t);
            held.push(places(&e.output_scene("left").unwrap()));
        }
        let (before, over) = (places_over(&asked, PICTURES), places_over(&held, PICTURES));
        eprintln!("{kind:?}: {before} places over, {over} after the limit");
        hostile += usize::from(before >= 16);
        assert!(over < 16, "{kind:?}: {over} of 64 places");
    }
    assert!(
        hostile > 0,
        "the pulse made no look flash, so nothing was held"
    );
}
