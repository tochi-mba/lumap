//! The rule for light and people, checked against people and not against the mask: whatever the
//! camera does, a shadow effect puts nothing but the backlight on somebody's face.

#![allow(clippy::unwrap_used)]

use super::*;
use std::collections::VecDeque;

const DT: f64 = 1.0 / 30.0;
const SIZE: (u32, u32) = (160, 90);

/// Somebody in the light: where their middle is, the row of the top of their head, and how tall
/// they are, in pixels.
#[derive(Debug, Clone, Copy)]
struct Person {
    x: f64,
    top: f64,
    tall: f64,
}

impl Person {
    fn face(self, x: u32, y: u32) -> bool {
        let r = self.tall * 0.075;
        let (dx, dy) = (
            f64::from(x) + 0.5 - self.x,
            f64::from(y) + 0.5 - self.top - r,
        );
        dx.hypot(dy) <= r
    }

    fn covers(self, x: u32, y: u32) -> bool {
        let (dx, y1) = (f64::from(x) + 0.5 - self.x, f64::from(y) + 0.5);
        let shoulders = self.top + self.tall * 0.15 - 0.5;
        let body = dx.abs() <= self.tall * 0.13 && y1 >= shoulders && y1 <= self.top + self.tall;
        body || self.face(x, y)
    }
}

/// The shadow `people` cast.
fn shadow_of(people: &[Person]) -> Gray {
    Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
        if people.iter().any(|p| p.covers(x, y)) {
            255
        } else {
            0
        }
    })
}

/// Both effects, with and without a camera's dark backdrop.
fn every_way(mut check: impl FnMut(&str, &mut dyn FnMut(&Gray) -> Rgba)) {
    let dark = Gray::new(SIZE.0, SIZE.1);
    for backdrop in [None, Some(&dark)] {
        let look = Look {
            color: [0.85, 0.3, 1.0, 1.0],
            backdrop,
        };
        for monsters in [false, true] {
            let mut play = ShadowPlay::new(SIZE.0, SIZE.1);
            let mut t = 0.0;
            let mut draw = |mask: &Gray| {
                let mut out = Rgba::default();
                if monsters {
                    play.monsters(&mut out, mask, &look, DT, t);
                } else {
                    play.fill(&mut out, mask, &look, DT, t);
                }
                t += DT;
                out
            };
            let name = format!("monsters {monsters}, camera {}", backdrop.is_some());
            check(&name, &mut draw);
        }
    }
}

/// Whether a pixel shows more than the backlight.
fn lit(px: [u8; 4]) -> bool {
    let backlight = px[..3] == [255, 255, 255] && px[3] <= 77;
    px[3] > 0 && !backlight
}

/// Whether `out` lights any pixel `on` is true for.
fn lights(out: &Rgba, on: impl Fn(u32, u32) -> bool) -> bool {
    (0..SIZE.1).any(|y| (0..SIZE.0).any(|x| on(x, y) && lit(out.get(x, y))))
}

#[test]
fn nothing_but_the_backlight_is_ever_in_a_shadow_at_any_age_of_it() {
    every_way(|name, draw| {
        let mut drew = 0;
        for i in 0..200_i32 {
            // Two seconds still, two seconds walking, then still again.
            let x = 50.0 + 0.9 * f64::from((i - 60).clamp(0, 60));
            let mask = shadow_of(&[Person {
                x,
                top: 8.0,
                tall: 75.0,
            }]);
            let out = draw(&mask);
            assert!(
                !lights(&out, |x, y| mask.get(x, y) > 0),
                "{name}: light in the shadow in frame {i}"
            );
            drew += usize::from(lights(&out, |_, _| true));
        }
        assert!(drew > 60, "{name}: the trick shows beside it: {drew}");
    });
}

#[test]
fn a_camera_a_second_and_a_half_late_puts_no_light_on_a_face() {
    // Somebody stands, walks across, stands and walks back, and a child stands by.
    let grown = |i: i32| {
        let part = f64::from(i % 75) / 75.0;
        let x = match i / 75 % 4 {
            0 => 50.0,
            1 => 50.0 + 55.0 * part,
            2 => 105.0,
            _ => 105.0 - 55.0 * part,
        };
        Person {
            x,
            top: 6.0,
            tall: 78.0,
        }
    };
    let child = Person {
        x: 128.0,
        top: 44.0,
        tall: 40.0,
    };
    for with_child in [false, true] {
        every_way(|name, draw| {
            let mut late: VecDeque<Gray> = VecDeque::new();
            let mut drew = 0;
            for i in 0..400 {
                let mut people = vec![grown(i)];
                if with_child {
                    people.push(child);
                }
                late.push_back(shadow_of(&people));
                let mask = if late.len() > 45 {
                    late.pop_front().unwrap()
                } else {
                    Gray::new(SIZE.0, SIZE.1)
                };
                let out = draw(&mask);
                for p in &people {
                    assert!(
                        !lights(&out, |x, y| p.face(x, y)),
                        "{name}: light on the face of {p:?} in frame {i}"
                    );
                }
                drew += usize::from(lights(&out, |_, _| true));
            }
            assert!(with_child || drew > 60, "{name}: it shows: {drew}");
        });
    }
}

#[test]
fn somebody_the_camera_loses_stays_in_the_dark() {
    let grown = Person {
        x: 50.0,
        top: 6.0,
        tall: 78.0,
    };
    let child = Person {
        x: 95.0,
        top: 44.0,
        tall: 40.0,
    };
    let everybody = shadow_of(&[grown, child]);
    let headless = {
        let whole = shadow_of(&[grown]);
        Gray::from_fn(
            SIZE.0,
            SIZE.1,
            |x, y| if y < 26 { 0 } else { whole.get(x, y) },
        )
    };
    // What the camera sees after two seconds, and who must stay dark whatever it says.
    let cases = [
        ("everybody lost", Gray::new(SIZE.0, SIZE.1), [grown, child]),
        ("the child lost", shadow_of(&[grown]), [grown, child]),
        ("the head lost", headless, [grown, grown]),
    ];
    for (what, after, people) in &cases {
        let before = if *what == "the head lost" {
            shadow_of(&[grown])
        } else {
            everybody.clone()
        };
        every_way(|name, draw| {
            for i in 0..240 {
                let out = draw(if i < 60 { &before } else { after });
                for p in people {
                    assert!(
                        !lights(&out, |x, y| p.face(x, y)),
                        "{what}, {name}: light on a face in frame {i}"
                    );
                }
            }
        });
    }
}

/// The most times a second `light` falls by a tenth of full brightness or more and comes back.
fn flashes(light: &[f64]) -> usize {
    let (mut high, mut low, mut up) = (light[0], light[0], true);
    let mut falls = Vec::new();
    for (i, &v) in light.iter().enumerate() {
        high = high.max(v);
        low = low.min(v);
        if up && v <= high - 25.0 {
            falls.push(i);
            (up, low) = (false, v);
        } else if !up && v >= low + 25.0 {
            (up, high) = (true, v);
        }
    }
    (0..light.len())
        .map(|from| {
            falls
                .iter()
                .filter(|f| (from..from + 30).contains(*f))
                .count()
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn a_shadow_that_jumps_about_never_makes_the_light_flash_more_than_three_times_a_second() {
    let at = |x: f64| {
        shadow_of(&[Person {
            x,
            top: 6.0,
            tall: 78.0,
        }])
    };
    let (here, there) = (at(60.0), at(68.0));
    for every in [1, 2, 4, 5, 7, 10] {
        every_way(|name, draw| {
            let frames: Vec<Rgba> = (0..150)
                .map(|i| {
                    draw(if i > 60 && i / every % 2 == 1 {
                        &there
                    } else {
                        &here
                    })
                })
                .collect();
            assert!(frames.iter().any(|f| lights(f, |_, _| true)), "{name}");
            for y in (40..90).step_by(3) {
                for x in (20..140).step_by(2) {
                    let light: Vec<f64> = frames
                        .iter()
                        .map(|f| {
                            let px = f.get(x, y);
                            f64::from(px[0].max(px[1]).max(px[2])) * f64::from(px[3]) / 255.0
                        })
                        .collect();
                    let n = flashes(&light);
                    assert!(n <= 3, "{name}, every {every}: {n} a second at ({x}, {y})");
                }
            }
        });
    }
}
