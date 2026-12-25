//! The hands the camera's worker follows: the models, who is followed, and the picture new hands
//! are looked for in.

use lumap_vision::correspondence::Correspondence;
use lumap_vision::expect::ExpectedRange;
use lumap_vision::gestures::HandPose;
use lumap_vision::hand_track::Follower;
#[cfg(feature = "hands")]
use lumap_vision::hands::HandTracker;
use lumap_vision::{Gray, Rgba};
#[cfg(feature = "hands")]
use std::sync::{Mutex, PoisonError};

/// A number that tells one camera map from another without comparing them whole: every editor
/// frame sends a map, nearly always the same one.
pub(super) fn map_mark(map: &Correspondence) -> u64 {
    let size = [map.cam_w, map.cam_h, map.proj_w, map.proj_h];
    let step = (map.proj.len() / 1024).max(1);
    let places = map.proj.iter().step_by(step).flatten().map(|v| v.to_bits());
    size.into_iter().chain(places).fold(0, |mark: u64, v| {
        (mark.rotate_left(5) ^ u64::from(v)).wrapping_mul(0x517c_c1b7_2722_0a95)
    })
}

/// Keeps `rgba` intact outside projector reach and around pixels differing from `exp`, while
/// muting pure projected background far from any foreground change so that a new hand is never
/// found in projected graphics.
pub(super) fn mask_for_hands(rgba: &Rgba, grey: &Gray, exp: &ExpectedRange, out: &mut Rgba) {
    out.width = rgba.width;
    out.height = rgba.height;
    out.data.clone_from(&rgba.data);
    let (w, h) = (grey.width as usize, grey.height as usize);
    if w == 0 || h == 0 || exp.width != grey.width || exp.height != grey.height {
        return;
    }
    let n = w * h;
    let mut active = vec![false; n];
    for (i, slot) in active.iter_mut().enumerate() {
        let (x, y) = ((i % w) as u32, (i / w) as u32);
        if !exp.reach[i] || exp.outside(x, y, grey.data[i]) > 10 {
            *slot = true;
        }
    }
    // Dilate active regions by 12 px on a coarse 4x4 grid so hand palms stay completely intact.
    let (cw, ch) = (w.div_ceil(4), h.div_ceil(4));
    let mut coarse = vec![false; cw * ch];
    for y in 0..h {
        for x in 0..w {
            if active[y * w + x] {
                let (cx, cy) = (x / 4, y / 4);
                for dy in -3isize..=3 {
                    for dx in -3isize..=3 {
                        let (nx, ny) = (cx as isize + dx, cy as isize + dy);
                        if nx >= 0 && ny >= 0 && nx < cw as isize && ny < ch as isize {
                            coarse[ny as usize * cw + nx as usize] = true;
                        }
                    }
                }
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            if !coarse[(y / 4) * cw + (x / 4)] {
                let k = (y * w + x) * 4;
                out.data[k] = 0;
                out.data[k + 1] = 0;
                out.data[k + 2] = 0;
            }
        }
    }
}

/// Hand tracking when this build has it and the models are installed; nothing otherwise. The
/// models are loaded when the first hand is asked for, and go to the next worker afterwards: a
/// phone that drops out and comes back starts a new one each time. Who is followed ends with
/// the worker: the next one may watch another camera.
#[derive(Default)]
pub(super) struct HandRunner {
    follower: Follower,
    #[cfg(feature = "hands")]
    tracker: Option<HandTracker>,
    #[cfg(feature = "hands")]
    tried: bool,
}

/// The models a worker that ended has left.
#[cfg(feature = "hands")]
static SPARE: Mutex<Option<HandTracker>> = Mutex::new(None);

#[cfg(feature = "hands")]
impl Drop for HandRunner {
    fn drop(&mut self) {
        if let Some(tracker) = self.tracker.take() {
            *SPARE.lock().unwrap_or_else(PoisonError::into_inner) = Some(tracker);
        }
    }
}

impl HandRunner {
    /// Lets everybody go: the camera sees the room from somewhere else.
    pub(super) fn reset(&mut self) {
        self.follower.reset();
    }

    /// Whether as many hands are followed as may be, so that no new one is looked for.
    pub(super) fn full(&self) -> bool {
        self.follower.full()
    }

    /// How long the palm is, in pixels, of a hand that is there and cannot be read.
    pub(super) fn glimpse(&self) -> Option<f32> {
        self.follower.glimpse()
    }

    /// The hands in the camera's picture `frame`, taken at `t` seconds; new ones are looked for
    /// in `search`, near `people` among other places.
    #[cfg(feature = "hands")]
    pub(super) fn follow(
        &mut self,
        frame: &Rgba,
        search: &Rgba,
        people: &[&Gray],
        t: f64,
        models: Option<&std::path::Path>,
    ) -> Vec<HandPose> {
        if !std::mem::replace(&mut self.tried, true) {
            let spare = SPARE.lock().unwrap_or_else(PoisonError::into_inner).take();
            self.tracker = spare.or_else(|| {
                HandTracker::load(models?)
                    .map_err(|e| log::warn!("hand tracking off: {e}"))
                    .ok()
            });
        }
        let Some(tracker) = &self.tracker else {
            return Vec::new();
        };
        tracker.follow(&mut self.follower, frame, search, people, t)
    }

    #[cfg(not(feature = "hands"))]
    #[allow(clippy::unused_self)]
    pub(super) fn follow(
        &mut self,
        _frame: &Rgba,
        _search: &Rgba,
        _people: &[&Gray],
        _t: f64,
        _models: Option<&std::path::Path>,
    ) -> Vec<HandPose> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_map_is_told_from_another_by_a_glance() {
        let map = |first: f32| Correspondence {
            cam_w: 4,
            cam_h: 2,
            proj_w: 100,
            proj_h: 50,
            proj: [[first, 2.0], [f32::NAN, f32::NAN]].repeat(4),
            confidence: vec![255; 8],
            band: Vec::new(),
        };
        // The same map sent again is the same, the places nothing is known of included.
        assert_eq!(map_mark(&map(1.0)), map_mark(&map(1.0)));
        assert_ne!(map_mark(&map(1.0)), map_mark(&map(1.5)));
        let mut other_camera = map(1.0);
        (other_camera.cam_w, other_camera.cam_h) = (2, 4);
        assert_ne!(map_mark(&map(1.0)), map_mark(&other_camera));
    }

    #[test]
    fn only_what_the_projector_shows_is_hidden_from_the_search() {
        // The projector lights the whole 64 by 32 picture to 100; something at 200 stands in it.
        let grey = Gray::from_fn(64, 32, |x, y| {
            if (4..8).contains(&x) && (4..8).contains(&y) {
                200
            } else {
                100
            }
        });
        let picture = Rgba::from_fn(64, 32, |x, y| [grey.get(x, y); 4]);
        let shown = ExpectedRange {
            width: 64,
            height: 32,
            lo: vec![95; 64 * 32],
            hi: vec![105; 64 * 32],
            reach: vec![true; 64 * 32],
            gain: 1.0,
            offset: 0.0,
        };
        let mut search = Rgba::default();
        mask_for_hands(&picture, &grey, &shown, &mut search);
        assert_eq!(search.get(5, 5), [200; 4]);
        assert_eq!(search.get(12, 5)[0], 100, "beside it");
        assert_eq!(search.get(50, 20)[0], 0, "the projector's own picture");
    }
}
