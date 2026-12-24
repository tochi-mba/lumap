//! `MediaPipe` palm detection and hand landmarks through pure-Rust `tract` inference.
//!
//! Two models: one finds palms in a picture or a piece of it, the other finds the 21 points of
//! a hand in a piece cut out round a palm, or round where the hand was in the picture before
//! (`hand_track` says where to look). Both want what they were trained on, as the published
//! reference code feeds it: colours from 0 to 1, the picture's own shape (black beside it, never
//! squashed), and the hand upright, fingers up, about three palms big.

use crate::gestures::HandPose;
use crate::hand_track::{Cut, Follower, LookForHands, Palm, MOST_HANDS};
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;
use std::path::Path;
use std::sync::Arc;
use tract_onnx::prelude::*;

type Plan = Arc<TypedRunnableModel>;

/// The palm finder's picture, pixels across and down.
const PALM_SIZE: usize = 192;
/// The hand model's picture, pixels across and down.
const HAND_SIZE: usize = 224;
/// Numbers the palm finder gives for each place it looks: a box and seven points.
const PER_PLACE: usize = 18;
/// A palm less sure than this is not one.
const PALM_SURE: f32 = 0.5;
/// The hand model's own "this is a hand" must be at least this.
const HAND_SURE: f32 = 0.5;
/// Two palms sharing more than this of their boxes are one.
const SAME_PALM: f32 = 0.3;
/// The most palms taken from one look: more than there may be hands, so that the ones followed
/// already do not hide a new one.
const MOST_PALMS: usize = 4;
/// The hand model's answers, in order: the 21 points in its picture, whether it is a hand, left
/// or right, and the same points again in metres (which say nothing of where they are).
const ANSWERS: [usize; 4] = [63, 1, 1, 63];

impl Cut {
    /// What is in the square, `size` pixels across and down, colours 0 to 1 and black outside
    /// the picture. Each pixel is the mean of what it covers, so a thin finger in a large
    /// picture is not stepped over.
    fn pixels(&self, frame: &Rgba, size: usize) -> Vec<f32> {
        let fine = (self.side / size as f32).ceil().clamp(1.0, 8.0) as usize;
        let total = (size * fine) as f32;
        let mut out = Vec::with_capacity(size * size * 3);
        for y in 0..size {
            for x in 0..size {
                let mut sum = [0.0f32; 3];
                for j in 0..fine {
                    for i in 0..fine {
                        let u = ((x * fine + i) as f32 + 0.5) / total;
                        let v = ((y * fine + j) as f32 + 0.5) / total;
                        let [px, py] = self.at(u, v);
                        let inside = px >= 0.0
                            && py >= 0.0
                            && px < frame.width as f32
                            && py < frame.height as f32;
                        if inside {
                            let p = frame.get(px as u32, py as u32);
                            for (s, c) in sum.iter_mut().zip(p) {
                                *s += f32::from(c);
                            }
                        }
                    }
                }
                out.extend(sum.map(|s| s / (fine * fine) as f32 / 255.0));
            }
        }
        out
    }

    fn tensor(&self, frame: &Rgba, size: usize) -> Option<Tensor> {
        Tensor::from_shape(&[1, size, size, 3], &self.pixels(frame, size)).ok()
    }
}

/// Loaded palm detector and landmark estimator.
pub struct HandTracker {
    palm: Plan,
    landmark: Plan,
    /// The middle of every place the palm finder looks at, 0 to 1.
    places: Vec<[f32; 2]>,
}

impl HandTracker {
    /// Loads both pinned ONNX models from `dir`. Refuses models that answer in another shape
    /// than the ones lumap knows how to read.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let places = places();
        let load = |name: &str, answers: &[usize]| -> Result<Plan, String> {
            let model = onnx()
                .model_for_path(dir.join(name))
                .map_err(|e| e.to_string())?
                .into_optimized()
                .map_err(|e| e.to_string())?;
            let count = model.output_outlets().map_err(|e| e.to_string())?.len();
            let mut sizes = Vec::with_capacity(count);
            for i in 0..count {
                let fact = model.output_fact(i).map_err(|e| e.to_string())?;
                let size = fact.shape.volume().as_i64();
                sizes.push(size.and_then(|n| usize::try_from(n).ok()).unwrap_or(0));
            }
            if sizes != answers {
                return Err(format!(
                    "{name} answers in another shape than expected ({sizes:?}, not {answers:?})"
                ));
            }
            model.into_runnable().map_err(|e| e.to_string())
        };
        Ok(Self {
            palm: load(
                "palm_detection_mediapipe_2023feb.onnx",
                &[places.len() * PER_PLACE, places.len()],
            )?,
            landmark: load("handpose_estimation_mediapipe_2023feb.onnx", &ANSWERS)?,
            places,
        })
    }

    /// The hands in one picture, looked at once as a whole and as if it were the first: up to
    /// two, the surest palm first. A camera's hands are followed with [`HandTracker::follow`].
    pub fn track(&mut self, frame: &Rgba) -> Vec<HandPose> {
        let whole = Cut::whole((frame.width, frame.height));
        self.palms(&whole, frame)
            .iter()
            .take(MOST_HANDS)
            .filter_map(|p| self.points(&Cut::hand(p)?, frame))
            .collect()
    }

    /// The hands in the next picture of a camera, `frame`, taken at `t` seconds, followed from
    /// the ones before (see [`Follower::follow`]). New hands are looked for in `search`: the
    /// same picture, without what is known to be the projector's own. A hand that was found is
    /// read in `frame`, so nothing of it is ever missing. They are looked for near `people` too:
    /// masks as large as the picture, with anything but black where somebody is.
    pub fn follow(
        &self,
        follower: &mut Follower,
        frame: &Rgba,
        search: &Rgba,
        people: &[&Gray],
        t: f64,
    ) -> Vec<HandPose> {
        if !follower.full() {
            follower.notice(search);
            for mask in people {
                follower.see_people(mask);
            }
        }
        let mut look = Looking {
            models: self,
            frame,
            search,
        };
        follower.follow(&mut look, (frame.width, frame.height), t)
    }

    /// The palms in the piece `cut` of `frame`, the surest first.
    fn palms(&self, cut: &Cut, frame: &Rgba) -> Vec<Palm> {
        let answers = cut
            .tensor(frame, PALM_SIZE)
            .and_then(|t| run(&self.palm, t));
        let Some([boxes, scores]) = answers.as_deref() else {
            return Vec::new();
        };
        let mut palms: Vec<Palm> = self
            .places
            .iter()
            .zip(scores)
            .zip(boxes.chunks_exact(PER_PLACE))
            .filter_map(|((place, score), b)| {
                let score = sigmoid(*score);
                (score >= PALM_SURE).then(|| read_palm(cut, *place, score, b))
            })
            .collect();
        palms.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut kept: Vec<Palm> = Vec::new();
        for p in palms {
            if kept.len() < MOST_PALMS && kept.iter().all(|q| p.shared(q) < SAME_PALM) {
                kept.push(p);
            }
        }
        kept
    }

    /// The hand `cut` is round in `frame`.
    fn points(&self, cut: &Cut, frame: &Rgba) -> Option<HandPose> {
        let answers = run(&self.landmark, cut.tensor(frame, HAND_SIZE)?)?;
        read_hand(cut, &answers)
    }
}

/// The models on one picture, as [`Follower`] asks for them.
struct Looking<'a> {
    models: &'a HandTracker,
    frame: &'a Rgba,
    search: &'a Rgba,
}

impl LookForHands for Looking<'_> {
    fn palms(&mut self, cut: &Cut) -> Vec<Palm> {
        self.models.palms(cut, self.search)
    }

    fn points(&mut self, cut: &Cut) -> Option<HandPose> {
        self.models.points(cut, self.frame)
    }
}

/// Runs `model` on `input` and gives its answers in the model's order.
fn run(model: &Plan, input: Tensor) -> Option<Vec<Vec<f32>>> {
    let out = model.run(tvec!(input.into_tvalue())).ok()?;
    out.iter()
        .map(|o| {
            let v = o.to_plain_array_view::<f32>().ok()?;
            Some(v.iter().copied().collect())
        })
        .collect()
}

/// One palm out of the finder's numbers for one place: a middle, a size and seven points, all
/// measured from the place.
fn read_palm(cut: &Cut, place: [f32; 2], score: f32, b: &[f32]) -> Palm {
    let size = PALM_SIZE as f32;
    let at = |i: usize| cut.at(place[0] + b[i] / size, place[1] + b[i + 1] / size);
    Palm {
        centre: at(0),
        size: [b[2], b[3]].map(|v| v.abs() / size * cut.side),
        points: std::array::from_fn(|k| at(4 + 2 * k)),
        score,
    }
}

/// The hand in the model's answers about `cut` (see [`ANSWERS`]), in picture pixels. `None`
/// when the model says that it is not one.
fn read_hand(cut: &Cut, answers: &[Vec<f32>]) -> Option<HandPose> {
    let [points, sure, side, _metres] = answers else {
        return None;
    };
    // Already 0 to 1. A palm that looked sure does not outvote it.
    let sure = *sure.first()?;
    if sure.is_nan() || sure < HAND_SURE || points.len() < 63 {
        return None;
    }
    let size = HAND_SIZE as f32;
    let landmarks = std::array::from_fn(|i| {
        let [x, y] = cut.at(points[i * 3] / size, points[i * 3 + 1] / size);
        Vec2::new(f64::from(x), f64::from(y))
    });
    Some(HandPose {
        landmarks,
        handedness: f64::from(side.first().copied().unwrap_or(0.5)),
        score: f64::from(sure),
        track: 0,
        carried: false,
    })
}

fn sigmoid(v: f32) -> f32 {
    1.0 / (1.0 + (-v).exp())
}

/// Where the palm finder looks: two places per cell of a fine grid, six of a coarse one.
fn places() -> Vec<[f32; 2]> {
    let mut out = Vec::with_capacity(2016);
    for (stride, times) in [(8, 2), (16, 6)] {
        let grid = PALM_SIZE / stride;
        for y in 0..grid {
            for x in 0..grid {
                let middle = [x, y].map(|v| (v as f32 + 0.5) / grid as f32);
                out.extend(std::iter::repeat_n(middle, times));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn near(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01
    }

    /// A palm 40 pixels long whose fingers point along `to`, its wrist at (200, 100).
    fn palm(to: [f32; 2]) -> Palm {
        let side = [-to[1], to[0]];
        let at = |along: f32, aside: f32| {
            [
                200.0 + to[0] * along + side[0] * aside,
                100.0 + to[1] * along + side[1] * aside,
            ]
        };
        Palm {
            centre: at(20.0, 0.0),
            size: [40.0; 2],
            points: [
                at(0.0, 0.0),
                at(38.0, -15.0),
                at(40.0, 0.0),
                at(38.0, 8.0),
                at(34.0, 15.0),
                at(8.0, -12.0),
                at(20.0, -15.0),
            ],
            score: 0.9,
        }
    }

    #[test]
    fn a_hand_is_cut_out_upright_and_towards_its_fingers() {
        for to in [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-0.6, 0.8]] {
            let cut = Cut::hand(&palm(to)).unwrap();
            // The fingers are up in the cut-out, whichever way they point in the picture.
            assert!(near(cut.down, [-to[0], -to[1]]), "{to:?} {cut:?}");
            assert!((cut.side - 120.0).abs() < 0.01, "three palms");
            // The palm's middle is 20 along; the cut-out's is 0.4 palms further.
            let want = [200.0 + to[0] * 36.0, 100.0 + to[1] * 36.0];
            assert!(near(cut.centre, want), "{to:?} {cut:?}");
            // Not mirrored: right of up is right.
            let turn = cut.across[0] * cut.down[1] - cut.across[1] * cut.down[0];
            assert!((turn - 1.0).abs() < 0.01);
        }
        let mut flat = palm([1.0, 0.0]);
        flat.points = [[5.0, 5.0]; 7];
        assert!(Cut::hand(&flat).is_none());
    }

    #[test]
    fn a_wide_picture_keeps_its_shape_and_colours_run_from_0_to_1() {
        let frame = Rgba::from_fn(
            64,
            32,
            |x, _| if x < 32 { [255; 4] } else { [0, 0, 0, 255] },
        );
        let pixels = Cut::whole((64, 32)).pixels(&frame, 16);
        let at = |x: usize, y: usize| pixels[(y * 16 + x) * 3];
        // Black above and below, the picture across the middle.
        assert_eq!((at(2, 0), at(2, 3), at(2, 12)), (0.0, 0.0, 0.0));
        assert_eq!((at(2, 4), at(2, 11), at(13, 8)), (1.0, 1.0, 0.0));
    }

    #[test]
    fn the_points_in_the_picture_are_read_and_not_the_ones_in_metres() {
        let cut = Cut {
            centre: [300.0, 200.0],
            across: [1.0, 0.0],
            down: [0.0, 1.0],
            side: 224.0,
        };
        let mut points = vec![112.0; 63];
        (points[24], points[25]) = (50.0, 10.0);
        let answers = |sure: f32| vec![points.clone(), vec![sure], vec![0.9], vec![0.03; 63]];
        let hand = read_hand(&cut, &answers(0.8)).unwrap();
        assert_eq!(hand.landmarks[8], Vec2::new(238.0, 98.0));
        assert_eq!(hand.landmarks[0], Vec2::new(300.0, 200.0));
        assert!((hand.score - 0.8).abs() < 1e-6 && (hand.handedness - 0.9).abs() < 1e-6);
        // The model's own "this is not a hand" is final.
        assert!(read_hand(&cut, &answers(0.3)).is_none());
        assert!(read_hand(&cut, &answers(f32::NAN)).is_none());
        assert!(read_hand(&cut, &[]).is_none());
    }

    #[test]
    fn two_boxes_on_one_palm_are_one_palm() {
        let (a, mut b) = (palm([0.0, -1.0]), palm([0.0, -1.0]));
        assert!((a.shared(&b) - 1.0).abs() < 1e-6);
        b.centre[0] += 60.0;
        assert!(a.shared(&b) < 1e-6);
        assert_eq!(places().len(), 2016);
    }
}
