#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::room_fx::wonder_kit::fixture::{bare, lit, reads_the_room, room};
use crate::room_fx::{Lamp, Lamps};

#[test]
fn the_cobwebs_read_the_room() {
    reads_the_room(Cobwebs::new, 40);
}

#[test]
fn a_web_hangs_in_the_real_corner_between_its_two_real_edges() {
    let f = room(0);
    let webs = Cobwebs::new(&f, 1);
    let corner = f.anchors.corners[0].at;
    let first = &webs.webs()[0];
    assert_eq!(first.hub, corner);
    assert!(!first.hanging);
    for side in first.sides {
        let off = f.edge_dt.sample(side[0], side[1]);
        assert!(off < 3.0, "{side:?} is {off} from an edge");
    }
    // Under a shelf's end one side hangs free, straight down.
    for web in webs.webs().iter().filter(|w| w.hanging) {
        assert!((web.sides[1][0] - web.hub[0]).abs() < 1.0);
        assert!(web.sides[1][1] > web.hub[1] + 5.0);
    }
    // A bare wall has nothing to hang one from.
    let blank = bare();
    let mut none = Cobwebs::new(&blank, 1);
    assert!(none.webs().is_empty());
    let mut out = Rgba::default();
    none.render(&mut out, &blank, &Drive::default());
    assert_eq!(lit(&out), 0);
}

#[test]
fn the_web_is_spun_the_spider_comes_down_by_itself_and_a_beat_shakes_it() {
    let f = room(1);
    let mut webs = Cobwebs::new(&f, 1);
    let mut out = Rgba::default();
    let step = |audio: f32| Drive {
        audio,
        dt: 0.1,
        ..Drive::default()
    };
    let mut counts = Vec::new();
    let mut down_at = None;
    for i in 0..200 {
        webs.render(&mut out, &f, &step(0.0));
        counts.push(lit(&out));
        let hanging = (0..SPIDERS).any(|k| webs.spider(k).is_some_and(|(_, down)| down));
        if hanging && down_at.is_none() {
            down_at = Some(i);
        }
    }
    assert!(counts[5] > 0);
    assert!(counts[5] < counts[60], "{} then {}", counts[5], counts[60]);
    let down_at = down_at.unwrap();
    assert!(down_at > 90, "it sits a while first: {down_at}");
    // The same moment with a beat and without: the beat shakes the threads.
    let mut calm = Cobwebs::new(&f, 1);
    let mut shaken = Cobwebs::new(&f, 1);
    let (mut a, mut b) = (Rgba::default(), Rgba::default());
    for i in 0..80 {
        calm.render(&mut a, &f, &step(0.0));
        shaken.render(&mut b, &f, &step(if i == 78 { 1.0 } else { 0.0 }));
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
fn a_controller_lights_the_silk_its_trigger_drops_the_spider_and_a_spider_flees_it() {
    let f = room(0);
    let mut webs = Cobwebs::new(&f, 1);
    let hub = webs.webs()[0].hub;
    let (mut plain, mut out) = (Rgba::default(), Rgba::default());
    let step = |lamps: Lamps| Drive {
        lamps,
        dt: 0.1,
        ..Drive::default()
    };
    for _ in 0..90 {
        webs.render(&mut plain, &f, &step(Lamps::default()));
    }
    let start = webs.spider(0).unwrap();
    assert!(!start.1);
    // Beside the web, not on the spider: its trigger lets it down.
    let beside = [hub[0] + 2.0, hub[1] + 28.0];
    webs.render(&mut out, &f, &step(lamps(&[beside], Some(0))));
    let red = |o: &Rgba| -> i64 {
        let px = o.data.chunks_exact(4);
        px.map(|p| i64::from(p[0]) - i64::from(p[2])).sum()
    };
    assert!(red(&out) > red(&plain), "the silk near it turns red");
    assert!(webs.spider(0).unwrap().1, "on its thread");
    // One held right at it: a spider that sits there hurries off along its edge.
    let mut shy = Cobwebs::new(&f, 1);
    shy.render(&mut out, &f, &step(Lamps::default()));
    let at = shy.spider(0).unwrap().0;
    for _ in 0..15 {
        shy.render(&mut out, &f, &step(lamps(&[at], None)));
    }
    let now = shy.spider(0).unwrap().0;
    let gone = (now[0] - at[0]).hypot(now[1] - at[1]);
    assert!(gone > 10.0, "{gone} pixels in a second and a half");
}
