//! A press reaches every effect that has a big moment, once, and at the right time.

#![allow(clippy::unwrap_used)]

use super::super::{render, Runtime, State};
use super::*;
use lumap_core::geom::Vec2;
use lumap_core::project::{RoomEffect, RoomTuning, Source, SourceKind};
use lumap_vision::room_features::{FeatureKind, RoomFeature};
use lumap_vision::Gray;
use std::sync::Arc;

/// A thirtieth of a second.
const FRAME: Duration = Duration::from_micros(33_333);

/// What a frame `i` after `start` is handed when the effect was asked at `asked`, with a beat
/// that is `beat` fresh.
fn handed(calls: &mut Calls, start: Instant, i: u32, asked: Option<Instant>, beat: f32) -> Inputs {
    let mut inputs = Inputs {
        moment: asked,
        ..Inputs::default()
    };
    inputs.signals.beat_pulse = beat;
    calls.hand(&mut inputs, start + FRAME * i);
    inputs
}

#[test]
fn a_press_is_one_frame_and_a_trigger_that_dies_away() {
    let start = Instant::now();
    let mut calls = Calls::default();
    let asked = Some(start + FRAME * 3);
    let frames: Vec<Inputs> = (0..40)
        .map(|i| handed(&mut calls, start, i, asked, 0.0))
        .collect();
    let called: Vec<usize> = (0..40).filter(|&i| frames[i].signals.called).collect();
    assert_eq!(called, [3], "on its own time, and once");
    let pulse = |i: usize| frames[i].signals.trigger_pulse;
    assert!(pulse(2) <= 0.0 && pulse(3) > 0.99, "as a trigger pulled");
    assert!(pulse(4) < pulse(3) && pulse(39) < 0.05);
    // A real trigger pulled meanwhile is still the harder one.
    let mut inputs = Inputs::default();
    inputs.signals.trigger_pulse = 1.0;
    calls.hand(&mut inputs, start + FRAME * 40);
    assert!(inputs.signals.trigger_pulse > 0.99 && !inputs.signals.called);
}

#[test]
fn a_press_comes_right_after_a_beat_and_an_old_one_never() {
    let start = Instant::now();
    // The beat has only just landed: the press waits for it to pass.
    let mut calls = Calls::default();
    let beat = |i: u32| (-f64::from(i) / 30.0 / 0.15).exp() as f32;
    let first = (0..30).find(|&i| {
        handed(&mut calls, start, i, Some(start), beat(i))
            .signals
            .called
    });
    assert_eq!(
        first,
        Some(4),
        "0.41 of the beat is left at the fourth frame"
    );
    // Sound that never lets go holds it up for a quarter of a second at most.
    let mut calls = Calls::default();
    let first = (0..30).find(|&i| {
        handed(&mut calls, start, i, Some(start), 1.0)
            .signals
            .called
    });
    assert_eq!(first, Some(8));
    // A wall that was dark while somebody pressed does not do it when it comes back.
    let mut calls = Calls::default();
    assert!(
        (60..90).all(|i| !handed(&mut calls, start, i, Some(start), 0.0)
            .signals
            .called)
    );
}

#[test]
fn a_press_of_the_button_reaches_the_thread_that_draws_the_effect() {
    let mut e = crate::Editor::new(lumap_core::project::demo_project(), None);
    assert!(e.edit(|p| {
        p.sources.push(Source {
            id: "arcs".into(),
            kind: kind(RoomEffect::RoomArcs),
        });
        p.surfaces[0].source = "arcs".into();
    }));
    let mut runtime = Runtime::default();
    runtime.sync(&mut e, None);
    let handed = |r: &Runtime| r.attached["arcs"].1.lock().unwrap().moment;
    assert_eq!(handed(&runtime), None);
    let now = Instant::now();
    e.press_moment(None, now);
    assert!(e.status.contains("on its way"), "{}", e.status);
    e.press_moment(Some("arcs"), now);
    assert!(e.status.contains("still running"), "{}", e.status);
    runtime.sync(&mut e, None);
    assert_eq!(handed(&runtime), Some(now));
}

/// `effect` on the left projector, where the sound may not move it.
fn kind(effect: RoomEffect) -> SourceKind {
    SourceKind::Room {
        projector: "left".into(),
        effect,
        color: [1.0; 4],
        speed: 1.0,
        text: String::new(),
        tuning: RoomTuning {
            audio_react: 0.0,
            ..RoomTuning::default()
        },
    }
}

/// A room with a ledge, an upright edge and lines to draw along.
fn room() -> Arc<crate::scan::ScanData> {
    let mut scan = crate::scan::leaning_scan("left");
    let mut edges = Gray::new(scan.map.proj_w, scan.map.proj_h);
    for x in 30..290 {
        edges.set(x, 90, 255);
    }
    for y in 20..90 {
        edges.set(30, y, 255);
    }
    scan.edges = edges;
    let ledge = [(0.1, 0.5), (0.6, 0.5), (0.6, 0.52), (0.1, 0.52)];
    scan.features = vec![RoomFeature {
        normal: [0.0, -1.0],
        score: 1.0,
        ..RoomFeature::from_outline(
            "ledge-1",
            FeatureKind::Ledge,
            ledge.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
        )
    }];
    Arc::new(scan)
}

/// The second after `effect` was asked for its big moment (or not), two seconds in, in a
/// silent room.
fn second_after(effect: RoomEffect, pressed: bool) -> Vec<Vec<u8>> {
    let kind = kind(effect);
    let start = Instant::now();
    let inputs = Inputs {
        scan: Some(room()),
        // Somebody stands in the light, for the effects of shadows.
        sim_pointer: Some(([0.5, 0.4], false)),
        moment: pressed.then_some(start + FRAME * 60),
        ..Inputs::default()
    };
    let (mut state, mut calls) = (State::default(), Calls::default());
    let mut out = Vec::new();
    for i in 0..90 {
        let mut inputs = inputs.clone();
        calls.hand(&mut inputs, start + FRAME * i);
        let t = f64::from(i) / 30.0;
        let frame = render(&kind, &inputs, &mut state, 1.0 / 30.0, t, 0);
        if i >= 60 {
            out.push(frame.rgba.clone());
        }
    }
    out
}

/// No dead button, and no moment without one. When this names an effect that answers now and
/// has no sentence, give it one in `lumap-core`'s `project/room_moment.rs`.
#[test]
fn every_effect_with_a_moment_answers_a_press_and_no_other_does() {
    for effect in RoomEffect::ALL {
        let answers = second_after(effect, true) != second_after(effect, false);
        assert_eq!(answers, effect.moment().is_some(), "{effect:?}");
        if let Some(says) = effect.moment() {
            assert!(says.ends_with('.') && says.len() < 80, "{says}");
        }
    }
}
