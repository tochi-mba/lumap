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

/// The most times in a second the light goes from dark up by a tenth of full light, and is dark
/// again: 89 of 255 is a tenth of full light.
fn flashes(levels: &[u8]) -> usize {
    let count = |second: &[u8]| {
        let lit: Vec<bool> = second.iter().map(|v| *v >= 89).collect();
        lit.windows(2).filter(|w| w[0] && !w[1]).count()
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
    let (low, high) = (after.iter().min().unwrap(), after.iter().max().unwrap());
    assert!(
        *high < 95,
        "no tenth of full light left to flash by: {low} to {high}"
    );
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
