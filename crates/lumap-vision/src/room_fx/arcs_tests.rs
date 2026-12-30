//! Tests of Tesla arcs.

#![allow(clippy::float_cmp)]
use super::*;
use crate::room_fields::{Anchor, Field, Peak, RoomAnchors, VecField};

fn fields(w: u32, h: u32, anchors: RoomAnchors) -> RoomFields {
    let far = (w + h) as f32;
    RoomFields {
        width: w,
        height: h,
        edge_dt: Field::filled(w, h, far),
        edge_grad: VecField::new(w, h),
        crease_dt: Field::filled(w, h, far),
        crease_grad: VecField::new(w, h),
        structural_edge_dt: Field::filled(w, h, far),
        relief: Field::new(w, h),
        relief_grad: VecField::new(w, h),
        steps_proj: Field::new(w, h),
        unreached_mask: Field::new(w, h),
        unreached_edges: Field::new(w, h),
        unreached_dt: Field::filled(w, h, far),
        unreached_grad: VecField::new(w, h),
        clutter_keep: Field::filled(w, h, 1.0),
        albedo_luma: Field::filled(w, h, 0.5),
        darkness_pref: Field::filled(w, h, 0.5),
        blur_px: Field::new(w, h),
        anchors,
        reach: crate::reach::Reach::whole(w, h),
    }
}

fn corner(x: f32, y: f32) -> Anchor {
    Anchor {
        at: [x, y],
        normal: [0.0, -1.0],
        score: 1.0,
    }
}

/// Two far-apart clusters of corners and a peak: nearest-neighbour links alone would leave
/// them apart.
fn room() -> RoomFields {
    let anchors = RoomAnchors {
        corners: vec![
            corner(10.0, 10.0),
            corner(20.0, 12.0),
            corner(14.0, 22.0),
            corner(150.0, 70.0),
            corner(140.0, 78.0),
        ],
        peaks: vec![Peak {
            at: [146.0, 60.0],
            height: 0.5,
        }],
        ..RoomAnchors::default()
    };
    fields(160, 90, anchors)
}

/// Distance from `p` to the segment `a`-`b`.
fn off_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (abx, aby) = (b[0] - a[0], b[1] - a[1]);
    let len2 = abx * abx + aby * aby;
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len2).clamp(0.0, 1.0);
    (p[0] - a[0] - abx * t).hypot(p[1] - a[1] - aby * t)
}

fn connected(n: usize, links: &[(usize, usize)]) -> bool {
    let mut seen = vec![false; n];
    let mut todo = vec![0];
    seen[0] = true;
    while let Some(i) = todo.pop() {
        for &(a, b) in links {
            let next = if a == i {
                b
            } else if b == i {
                a
            } else {
                continue;
            };
            if !seen[next] {
                seen[next] = true;
                todo.push(next);
            }
        }
    }
    seen.iter().all(|s| *s)
}

fn frame<'a>() -> Drive<'a> {
    Drive {
        intensity: 1.0,
        dt: 1.0 / 30.0,
        ..Drive::default()
    }
}

fn dark(out: &Rgba) -> bool {
    out.data.chunks_exact(4).all(|p| p == [0, 0, 0, 0])
}

#[test]
fn the_web_joins_every_anchor_and_bolts_run_only_along_it() {
    let fields = room();
    let mut arcs = RoomArcs::new(&fields, 3);
    assert_eq!(arcs.nodes().len(), 6, "five corners and a peak");
    assert!(connected(arcs.nodes().len(), arcs.links()), "one web");
    let mut out = Rgba::default();
    let mut lit_frames = 0;
    for _ in 0..60 {
        arcs.render(&mut out, &fields, &frame());
        lit_frames += usize::from(!dark(&out));
        for bolt in &arcs.bolts {
            // Every point of a bolt strays at most ROUGH * (1 + 1/2 + ...) < 2 ROUGH of its
            // length from its link.
            let near = |p: [f32; 2]| {
                arcs.links().iter().any(|&(a, b)| {
                    let (na, nb) = (arcs.nodes()[a], arcs.nodes()[b]);
                    off_segment(p, na, nb) <= 2.0 * ROUGH * dist(na, nb) + 0.5
                })
            };
            assert!(bolt.path.iter().all(|p| near(*p)));
            let len = dist(bolt.path[0], bolt.path[POINTS - 1]);
            for fork in bolt.forks.iter().take(bolt.branches) {
                let reach = dist(fork.path[0], fork.path[FORK_POINTS - 1]);
                assert!(reach <= FORK * len + 0.5);
            }
        }
    }
    assert!(lit_frames > 40, "it keeps striking ({lit_frames} of 60)");
}

#[test]
fn at_intensity_0_in_silence_it_dies_away_to_true_black() {
    let fields = room();
    let mut arcs = RoomArcs::new(&fields, 9);
    let mut out = Rgba::default();
    for _ in 0..20 {
        arcs.render(&mut out, &fields, &frame());
    }
    assert!(!dark(&out));
    let calm = Drive {
        intensity: 0.0,
        ..frame()
    };
    for _ in 0..90 {
        arcs.render(&mut out, &fields, &calm);
    }
    assert!(dark(&out) && arcs.bolts() == 0);
    // A trigger alone strikes, even then.
    let pulled = Drive {
        trigger: 1.0,
        ..calm
    };
    arcs.render(&mut out, &fields, &pulled);
    assert!(arcs.bolts() > 0);
}

#[test]
fn every_lamp_throws_lightning_at_the_others_in_both_their_colours() {
    let fields = room();
    let mut arcs = RoomArcs::new(&fields, 5);
    let mut out = Rgba::default();
    let at = |number: u8, x: f32, rgb: [f32; 3]| Lamp {
        number,
        pos: [x, 45.0],
        rgb,
        ..Lamp::default()
    };
    let (red, green) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let mut drive = Drive {
        // Lamp 2 stands on another wall: out of this picture, never struck.
        lamps: [at(0, 20.0, red), at(2, 900.0, green), at(5, 140.0, green)]
            .into_iter()
            .collect(),
        ..frame()
    };
    let mut between = false;
    for _ in 0..240 {
        arcs.render(&mut out, &fields, &drive);
        between |= arcs.bolts.iter().any(|b| {
            let [a, c] = b.rgb;
            b.lamps == 0b10_0001 && (a[0] > 0.9) != (c[0] > 0.9)
        });
    }
    assert!(between, "from one lamp to the other");
    assert_eq!(arcs.take_strikes(), 0b10_0001);
    assert_eq!(arcs.take_strikes(), 0, "taken");
    // A pull throws it at the other lamp and at the corners at once.
    let before = arcs.bolts.len();
    let pulled = Lamp {
        trigger: 1.0,
        ..at(5, 140.0, green)
    };
    drive.lamps = [at(0, 20.0, red), pulled].into_iter().collect();
    arcs.render(&mut out, &fields, &drive);
    assert!(arcs.bolts.len() >= before + 4, "{before}");
}

#[test]
fn a_beat_strikes_at_once_and_a_chain_takes_the_whole_web() {
    let fields = room();
    let mut arcs = RoomArcs::new(&fields, 5);
    let mut out = Rgba::default();
    let beat = Drive {
        raw_beat: 1.0,
        audio: 0.5,
        ..frame()
    };
    arcs.render(&mut out, &fields, &beat);
    assert!(arcs.bolts() >= 5, "{}", arcs.bolts());
    let mut most = 0;
    for _ in 0..20 * 30 {
        arcs.render(&mut out, &fields, &frame());
        most = most.max(arcs.bolts());
    }
    assert!(most >= arcs.links().len(), "{most}");
}

#[test]
fn a_raised_hand_draws_a_bolt_and_clutter_stays_dark() {
    let mut fields = room();
    let mut arcs = RoomArcs::new(&fields, 5);
    let mut out = Rgba::default();
    let mut people = Gray::new(160, 90);
    for y in 40..90 {
        for x in 70..90 {
            people.set(x, y, 255);
        }
    }
    let hand = Drive {
        people: Some(&people),
        ..frame()
    };
    assert_eq!(RoomArcs::hand(&hand, 160, 90), Some([70.5, 40.5]));
    let mut reached = false;
    for _ in 0..90 {
        arcs.render(&mut out, &fields, &hand);
        reached |= arcs.bolts.iter().any(|b| b.path[0] == [70.5, 40.5]);
    }
    assert!(reached, "a bolt struck the hand");
    fields.clutter_keep.data.fill(0.0);
    arcs.render(&mut out, &fields, &hand);
    assert!(dark(&out));
}

#[test]
fn a_room_with_nothing_named_falls_back_on_its_edges_then_a_globe() {
    let mut bare = fields(120, 60, RoomAnchors::default());
    let globe = RoomArcs::new(&bare, 1);
    assert_eq!(globe.nodes().len(), 13, "a ring and the ball in the middle");
    assert!(connected(13, globe.links()));
    // An edge along row 30: points on it.
    bare.edge_dt = Field::from_fn(120, 60, |_, y| (y as f32 + 0.5 - 30.5).abs());
    bare.edge_grad = VecField {
        width: 120,
        height: 60,
        data: (0..60)
            .flat_map(|y| {
                let g = match y.cmp(&30) {
                    std::cmp::Ordering::Less => [0.0, -1.0],
                    std::cmp::Ordering::Greater => [0.0, 1.0],
                    std::cmp::Ordering::Equal => [0.0, 0.0],
                };
                std::iter::repeat_n(g, 120)
            })
            .collect(),
    };
    let edged = RoomArcs::new(&bare, 1);
    assert!(edged.nodes().len() >= 2);
    for p in edged.nodes() {
        assert!((p[1] - 30.5).abs() < 1.0, "{p:?} is on the edge");
    }
    assert!(connected(edged.nodes().len(), edged.links()));
    // An empty frame draws nothing and never panics.
    let mut none = RoomArcs::new(&RoomFields::default(), 1);
    let mut out = Rgba::default();
    none.render(&mut out, &RoomFields::default(), &frame());
    assert!(out.data.is_empty() && none.bolts() == 0);
}
