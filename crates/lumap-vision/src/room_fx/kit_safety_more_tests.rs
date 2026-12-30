//! Full-drive photosafety, pure-white, 2 s `FadeEnvelope`, and `cut_black()` checks for the
//! remaining mounted room effects beyond `kit_safety_tests.rs`.
//!
//! Together, `kit_safety_tests.rs` (18 effects) and this module (11 effects) verify 29 of the
//! 32 `RoomEffect::ALL` variants under hostile full drive. The three shadow-backlight effects
//! (`ShadowFill`, `ShadowMonsters`, `KeepShadow`) calibrate a steady camera-expected backlight
//! pool/wash and are tested in `shadowplay.rs` and `keep_shadow/tests.rs`.

use super::kit_safety_tests::{
    hostile_lamps, hostile_light_drive, nature_room_fixture, shelves_fixture,
    verify_effect_full_drive,
};
use super::CALLED;
use crate::image::{Gray, Rgba};
use crate::letters::face::dots;
use crate::letters::LetterRain;
use crate::room_fields::RoomFields;
use crate::room_fx::apart::{ApartLook, RoomApart};
use crate::room_fx::glass_lagoon::GlassLagoon;
use crate::room_fx::nature::Drive as NatureDrive;
use crate::room_fx::river::River;
use crate::room_fx::snow::Snowfall;
use crate::room_fx::stillness::{Sight, Stillness};
use crate::room_fx::{Kintsugi, RoomArcs, SecondAgo, ShadowPortals};
use crate::trace::Trace;

const RATE: usize = 30;

fn hostile_nature_drive<'a>(fields: &'a RoomFields, people: &'a Gray, i: usize) -> NatureDrive<'a> {
    let on = (i / 3).is_multiple_of(2);
    let pulse = if on { 1.0 } else { 0.0 };
    NatureDrive {
        fields,
        people,
        lamps: hostile_lamps(i, 1.0),
        trigger: pulse,
        audio: pulse,
        beat: pulse,
        raw_beat: if i >= RATE * 3 { CALLED } else { pulse },
        intensity: 1.0,
        respect_clutter: false,
        real_dt: None,
    }
}

#[test]
fn arcs_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (_solids, fields) = shelves_fixture();
    let mut arcs = RoomArcs::new(&fields, 7);
    verify_effect_full_drive("RoomArcs", |i, dt, out| {
        arcs.render(out, &fields, &hostile_light_drive(i, dt));
    });
}

#[test]
fn kintsugi_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (_solids, fields) = shelves_fixture();
    let mut kintsugi = Kintsugi::new(&fields, 7);
    verify_effect_full_drive("Kintsugi", |i, dt, out| {
        kintsugi.render(out, &fields, &hostile_light_drive(i, dt));
    });
}

#[test]
fn portals_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (_solids, fields) = shelves_fixture();
    let mut portals = ShadowPortals::new(&fields, 7);
    verify_effect_full_drive("ShadowPortals", |i, dt, out| {
        portals.render(out, &fields, &hostile_light_drive(i, dt));
    });
}

#[test]
fn snowfall_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (fields, people) = nature_room_fixture();
    let mut snow = Snowfall::new(&fields, 7);
    verify_effect_full_drive("Snowfall", |i, dt, out| {
        let drive = hostile_nature_drive(&fields, &people, i);
        snow.step(&drive, dt);
        snow.render(out, [1.0, 1.0, 1.0, 1.0], &drive);
    });
}

#[test]
fn trace_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (_solids, fields) = shelves_fixture();
    let mut trace = Trace::new(&fields, 7);
    verify_effect_full_drive("Trace", |i, dt, out| {
        trace.render(out, &fields, &hostile_light_drive(i, dt));
    });
}

#[test]
fn letters_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (solids, fields) = shelves_fixture();
    let mut rain = LetterRain::new(&fields, Some(&solids), "LIGHT ON THE WALL", &dots, 7);
    verify_effect_full_drive("LetterRain", |i, dt, out| {
        rain.render(out, &fields, &hostile_light_drive(i, dt));
    });
}

#[test]
fn river_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (fields, people) = nature_room_fixture();
    let mut river = River::new(&fields, 7);
    verify_effect_full_drive("River", |i, dt, out| {
        let drive = hostile_nature_drive(&fields, &people, i);
        river.step(&drive, dt);
        river.render(out, [1.0, 1.0, 1.0, 1.0], &drive);
    });
}

#[test]
fn stillness_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (fields, people) = nature_room_fixture();
    let mut stillness = Stillness::new(&fields, 7);
    verify_effect_full_drive("Stillness", |i, dt, out| {
        let drive = hostile_nature_drive(&fields, &people, i);
        stillness.step(&drive, Sight::Blind, dt, dt);
        stillness.render(out, [1.0, 1.0, 1.0, 1.0], &drive);
    });
}

#[test]
fn second_ago_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (_solids, fields) = shelves_fixture();
    let mut effect = SecondAgo::new(&fields, 7);
    verify_effect_full_drive("SecondAgo", |i, dt, out| {
        effect.render(out, &fields, &hostile_light_drive(i, dt), None);
    });
}

#[test]
fn room_apart_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (_solids, fields) = shelves_fixture();
    let photo = Rgba::from_fn(fields.width, fields.height, |x, y| {
        let r = 80u8.saturating_add((x % 120) as u8);
        let g = 100u8.saturating_add((y % 100) as u8);
        [r, g, 180, 255]
    });
    let mut apart = RoomApart::new(&fields, &photo, &[], 7);
    let look = ApartLook::default();
    verify_effect_full_drive("RoomApart", |i, dt, out| {
        apart.render(out, &fields, &hostile_light_drive(i, dt), &look);
    });
}

#[test]
fn glass_lagoon_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (fields, people) = nature_room_fixture();
    let mut lagoon = GlassLagoon::new(&fields, 7);
    verify_effect_full_drive("GlassLagoon", |i, dt, out| {
        let mut drive = hostile_nature_drive(&fields, &people, i);
        drive.real_dt = Some(dt);
        lagoon.render(out, [1.0; 4], &drive, dt);
    });
}
