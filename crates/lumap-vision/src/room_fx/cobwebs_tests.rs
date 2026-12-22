#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::room_fx::wonder_kit::fixture::{bare, lit, reads_the_room, room};
use crate::room_fx::{Lamp, Lamps};

#[test]
fn the_cobwebs_read_the_room() {
    reads_the_room(Cobwebs::new, 40);
}

#[test]
fn a_web_is_spun_in_the_corner_and_every_thread_holds_on_to_a_real_edge() {
    let f = room(0);
    let webs = Cobwebs::new(&f, 1);
    assert!(!webs.webs().is_empty());
    let corner = f.anchors.corners[0].at;
    let first = &webs.webs()[0];
    let off = (first.hub[0] - corner[0]).hypot(first.hub[1] - corner[1]);
    assert!(off < 10.0, "the hub hangs out of the corner: {off}");
    assert!(first.anchors.len() >= 3);
    for a in &first.anchors {
        assert!(f.edge_dt.sample(a[0], a[1]) < 1.0, "{a:?} is on an edge");
    }
    // Below the corner's hub is the shelf: the spider's thread stops there.
    assert!(first.drop < 10.0, "{}", first.drop);
    assert!(Cobwebs::new(&bare(), 1).webs().is_empty());
}

#[test]
fn the_web_is_spun_ring_by_ring_the_spider_drops_and_a_beat_shakes_it() {
    let f = room(1);
    let mut webs = Cobwebs::new(&f, 1);
    let mut out = Rgba::default();
    let step = |trigger: f32, audio: f32| Drive {
        trigger,
        audio,
        dt: 0.1,
        ..Drive::default()
    };
    let mut counts = Vec::new();
    // Ten seconds: before the spider's first drop, twelve seconds in.
    for _ in 0..100 {
        webs.render(&mut out, &f, &step(0.0, 0.0));
        counts.push(lit(&out));
    }
    assert!(counts[20] > 0);
    assert!(
        counts[20] < counts[99],
        "{} then {}",
        counts[20],
        counts[99]
    );
    assert!(webs.spider().is_none(), "it sits on its hub");
    webs.render(&mut out, &f, &step(1.0, 0.0));
    for _ in 0..25 {
        webs.render(&mut out, &f, &step(0.0, 0.0));
    }
    let hub = webs.webs()[0].hub;
    let spider = webs.spider().unwrap();
    assert!(
        spider[1] > hub[1] + 1.0,
        "it has dropped: {spider:?} under {hub:?}"
    );
    // The same moment with a beat and without: the beat shakes the threads.
    let mut calm = Cobwebs::new(&f, 1);
    let mut shaken = Cobwebs::new(&f, 1);
    let (mut a, mut b) = (Rgba::default(), Rgba::default());
    for i in 0..100 {
        calm.render(&mut a, &f, &step(0.0, 0.0));
        shaken.render(&mut b, &f, &step(0.0, if i == 98 { 1.0 } else { 0.0 }));
    }
    assert_ne!(a.data, b.data);
}

/// Controllers at these places, numbered in order, one of them (if any) just pulled.
fn lamps(at: &[[f32; 2]], pulled: Option<usize>) -> Lamps {
    at.iter()
        .enumerate()
        .map(|(i, pos)| Lamp {
            number: i as u8,
            pos: *pos,
            rgb: [1.0, 0.0, 0.0],
            trigger: if pulled == Some(i) { 1.0 } else { 0.0 },
            ..Lamp::default()
        })
        .collect()
}

#[test]
fn a_controller_lights_the_silk_and_its_trigger_drops_the_spider_beside_it() {
    let f = room(0);
    let count = Cobwebs::new(&f, 1).webs().len();
    for k in 0..count {
        let mut webs = Cobwebs::new(&f, 1);
        let hub = webs.webs()[k].hub;
        let (mut plain, mut out) = (Rgba::default(), Rgba::default());
        let step = |lamps: Lamps| Drive {
            lamps,
            dt: 0.1,
            ..Drive::default()
        };
        for _ in 0..90 {
            webs.render(&mut plain, &f, &step(Lamps::default()));
        }
        webs.render(&mut out, &f, &step(lamps(&[hub], Some(0))));
        // The silk round the hub has turned to the controller's red.
        let red = |o: &Rgba| -> i64 {
            let px = o.data.chunks_exact(4);
            px.map(|p| i64::from(p[0]) - i64::from(p[2])).sum()
        };
        assert!(red(&out) > red(&plain));
        let spider = webs.spider().unwrap();
        assert!((spider[0] - hub[0]).abs() < 0.01, "on web {k}: {spider:?}");
    }
}
