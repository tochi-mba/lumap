//! What the physics and nature room effects (Cascade and pool, Bioluminescent overgrowth, Room
//! wave tank, Perching fireflies) read every frame, and the little they share: where people
//! stand in the light, which way out of them is, and the clutter the show keeps dark.
//!
//! Every one of them is a fixed-size simulation: its buffers are sized when it is made, from
//! the frame's size and the scan's fields, and a step or a picture never allocates.

use super::fx_kit::CALLED;
use super::Lamps;
use crate::image::{Gray, Rgba};
use crate::room_fields::RoomFields;

/// What a physics and nature effect answers to this frame. Positions are in the frame's
/// pixels; every share is 0 to 1.
#[derive(Debug, Clone, Copy)]
pub struct Drive<'a> {
    /// The scan's fields at the frame's size.
    pub fields: &'a RoomFields,
    /// People's shadows (hands, shoulders, whole bodies) at the frame's size, anything above
    /// 0; an empty or blank mask when no camera watches.
    pub people: &'a Gray,
    /// The lamps that were located on this projector.
    pub lamps: Lamps,
    /// A trigger was pulled on any of them: 1 at once, dying away.
    pub trigger: f32,
    /// How hard the sound drives the effect (the beat over the bar, times the show's
    /// `audio_react`).
    pub audio: f32,
    /// 1 on a beat, dying away, times the show's `audio_react`.
    pub beat: f32,
    /// The beat itself: 1 the moment it lands, dying away after, whatever the show's
    /// `audio_react` (0 only when that is 0, or nothing plays). It says *when* something
    /// happens; `beat` says how big it is. [`CALLED`] on the frame somebody asked for the big
    /// moment. Read it through [`Drive::hit`].
    pub raw_beat: f32,
    /// How strong the effect is (the show's `intensity`).
    pub intensity: f32,
    /// Keeps the effect off what the scan marked to keep dark.
    pub respect_clutter: bool,
    /// Seconds since the last frame on the clock on the wall, whatever the show's speed for the
    /// effect: what follows real people goes by this. `None` where the two are the same.
    pub real_dt: Option<f32>,
}

impl<'a> Drive<'a> {
    /// A quiet room: no people, no lamp, no sound, at `intensity`.
    #[must_use]
    pub fn quiet(fields: &'a RoomFields, people: &'a Gray, intensity: f32) -> Self {
        Self {
            fields,
            people,
            lamps: Lamps::default(),
            trigger: 0.0,
            audio: 0.0,
            beat: 0.0,
            raw_beat: 0.0,
            intensity,
            respect_clutter: true,
            real_dt: None,
        }
    }

    /// How freshly a beat landed, 0 to 1: what a big moment waits for (`hit() > 0.6`). The
    /// raw beat, or the sized one where that is all a caller gives. On the one frame somebody
    /// asked for the big moment it is [`CALLED`], a little over 1.
    #[must_use]
    pub fn hit(&self) -> f32 {
        if self.raw_beat > 1.0 {
            return CALLED;
        }
        share(self.raw_beat).max(share(self.beat))
    }

    /// The intensity as a share, 0 to 1 (not-a-number reads as 0).
    #[must_use]
    pub fn strength(&self) -> f32 {
        share(self.intensity)
    }

    /// Whether someone's shadow covers `p`.
    #[must_use]
    pub fn person_at(&self, p: [f32; 2]) -> bool {
        person_at(self.people, p)
    }

    /// The way out of the people's shadows at `p` (unit length), or `None` where none is near
    /// enough to tell (within `reach` pixels).
    #[must_use]
    pub fn away_from_people(&self, p: [f32; 2], reach: f32) -> Option<[f32; 2]> {
        away(self.people, p, reach)
    }

    /// Whether an effect that keeps off clutter may go to `p` (its light allowed at least
    /// half way there).
    #[must_use]
    pub fn open(&self, p: [f32; 2]) -> bool {
        self.fields.light_allowed(p, self.respect_clutter) >= 0.5
    }
}

/// `v` as a share from 0 to 1; not-a-number reads as 0.
#[must_use]
pub fn share(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Whether `mask` is marked at `p` (outside the mask, or a mask of the wrong size: no).
#[must_use]
pub fn person_at(mask: &Gray, p: [f32; 2]) -> bool {
    if !p[0].is_finite() || !p[1].is_finite() || p[0] < 0.0 || p[1] < 0.0 {
        return false;
    }
    let (x, y) = (p[0] as u32, p[1] as u32);
    x < mask.width && y < mask.height && mask.is_consistent() && mask.get(x, y) > 0
}

/// The way out of what `mask` marks at `p`: toward the clear ones of eight probes `reach`
/// pixels round it (probes off the frame count for nothing, so the frame's border is never
/// taken for a way out). `None` when neither `p` nor any probe is marked; straight up when
/// every probe on the frame is.
#[must_use]
pub fn away(mask: &Gray, p: [f32; 2], reach: f32) -> Option<[f32; 2]> {
    const PROBES: [[f32; 2]; 8] = [
        [1.0, 0.0],
        [0.707, 0.707],
        [0.0, 1.0],
        [-0.707, 0.707],
        [-1.0, 0.0],
        [-0.707, -0.707],
        [0.0, -1.0],
        [0.707, -0.707],
    ];
    let mut push = [0.0f32; 2];
    let mut any = person_at(mask, p);
    let (w, h) = (mask.width as f32, mask.height as f32);
    for d in PROBES {
        let q = [p[0] + d[0] * reach, p[1] + d[1] * reach];
        if !(q[0] >= 0.0 && q[1] >= 0.0 && q[0] < w && q[1] < h) {
            continue;
        }
        if person_at(mask, q) {
            any = true;
        } else {
            push[0] += d[0];
            push[1] += d[1];
        }
    }
    if !any {
        return None;
    }
    let len = push[0].hypot(push[1]);
    if len > 1e-3 {
        Some([push[0] / len, push[1] / len])
    } else {
        // Inside, with shadow all round: straight up and out of it.
        Some([0.0, -1.0])
    }
}

/// Dims a finished (straight-alpha) frame where the show keeps clutter dark: each pixel's
/// opacity times the scan's `clutter_keep` there, and a pixel left fully clear is true black.
/// Does nothing unless `respect_clutter`, or when the fields are not the frame's size.
pub fn apply_clutter_mask(out: &mut Rgba, fields: &RoomFields, respect_clutter: bool) {
    let n = out.width as usize * out.height as usize;
    if !respect_clutter
        || fields.width != out.width
        || fields.height != out.height
        || fields.clutter_keep.data.len() != n
        || out.data.len() != n * 4
    {
        return;
    }
    for (px, keep) in out.data.chunks_exact_mut(4).zip(&fields.clutter_keep.data) {
        if px[3] == 0 || *keep >= 1.0 {
            continue;
        }
        let a = (f32::from(px[3]) * keep.clamp(0.0, 1.0)).round() as u8;
        if a == 0 {
            px.fill(0);
        } else {
            px[3] = a;
        }
    }
}

/// Wraps an angle into `[0, 2 pi)`.
#[must_use]
pub(crate) fn wrap_angle(a: f32) -> f32 {
    if a.is_finite() {
        a.rem_euclid(std::f32::consts::TAU)
    } else {
        0.0
    }
}

/// Small synthetic scans for the effects' tests.
#[cfg(test)]
pub(crate) mod fixture {
    use crate::image::{Gray, Rgba};
    use crate::room_features::{FeatureKind, RoomFeature};
    use crate::room_fields::{Field, Layers, RoomFields};
    use lumap_core::geom::Vec2;

    /// A feature boxed by normalised corners `(l, t)` and `(r, b)`.
    pub(crate) fn feature(kind: FeatureKind, l: f64, t: f64, r: f64, b: f64) -> RoomFeature {
        RoomFeature {
            normal: [0.0, -1.0],
            score: 0.9,
            ..RoomFeature::from_outline(
                &format!("{}-{l}-{t}", kind.name()),
                kind,
                vec![
                    Vec2::new(l, t),
                    Vec2::new(r, t),
                    Vec2::new(r, b),
                    Vec2::new(l, b),
                ],
            )
        }
    }

    /// The fields of a scan of `size` with these edges, relief, unreached patches and
    /// features (`None` for none).
    pub(crate) fn fields(
        size: (u32, u32),
        edges: Option<&Gray>,
        off_wall: Option<&Field>,
        unreached: Option<&Gray>,
        features: &[RoomFeature],
    ) -> RoomFields {
        let blank = Gray::new(size.0, size.1);
        let flat = Field::new(size.0, size.1);
        RoomFields::compute(&Layers {
            size,
            edges: edges.unwrap_or(&blank),
            off_wall: off_wall.unwrap_or(&flat),
            steps: &blank,
            unreached: unreached.unwrap_or(&blank),
            features,
            photo: &Rgba::new(0, 0),
            blur: None,
            projector_per_px: 1.0,
            reach: None,
        })
    }

    /// The number of lit pixels in `out`.
    pub(crate) fn lit(out: &Rgba) -> usize {
        out.data.chunks_exact(4).filter(|p| p[3] > 0).count()
    }

    /// True when every clear pixel of `out` is true black.
    pub(crate) fn clear_is_black(out: &Rgba) -> bool {
        out.data
            .chunks_exact(4)
            .all(|p| p[3] > 0 || p[..3] == [0, 0, 0])
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::room_fields::Field;

    #[test]
    fn people_push_out_and_clutter_dims_to_true_black() {
        let mask = Gray::from_fn(20, 20, |x, _| if x < 10 { 255 } else { 0 });
        assert!(person_at(&mask, [3.0, 3.0]));
        assert!(!person_at(&mask, [15.0, 3.0]));
        assert!(!person_at(&mask, [-1.0, 3.0]) && !person_at(&mask, [f32::NAN, 0.0]));
        // Just right of the shadow's edge: out is to the right.
        let out = away(&mask, [11.0, 10.0], 3.0).unwrap();
        assert!(out[0] > 0.9, "{out:?}");
        assert!(away(&mask, [18.0, 10.0], 3.0).is_none());
        // Deep inside: shadow all round, out is up.
        let full = Gray::from_fn(20, 20, |_, _| 255);
        assert_eq!(away(&full, [10.0, 10.0], 3.0), Some([0.0, -1.0]));

        let mut fields = RoomFields {
            width: 2,
            height: 1,
            clutter_keep: Field {
                width: 2,
                height: 1,
                data: vec![0.0, 0.5],
            },
            ..RoomFields::default()
        };
        let mut frame = Rgba::from_fn(2, 1, |_, _| [200, 100, 50, 200]);
        apply_clutter_mask(&mut frame, &fields, false);
        assert_eq!(frame.get(0, 0), [200, 100, 50, 200], "not asked to");
        apply_clutter_mask(&mut frame, &fields, true);
        assert_eq!(frame.get(0, 0), [0; 4], "inside the clutter: true black");
        assert_eq!(frame.get(1, 0), [200, 100, 50, 100]);
        fields.width = 3;
        apply_clutter_mask(&mut frame, &fields, true);
        assert_eq!(frame.get(1, 0)[3], 100, "the wrong size: untouched");
        assert_eq!(share(f32::NAN), 0.0);
        assert_eq!(share(2.0), 1.0);
        assert!((wrap_angle(-1.0) - (std::f32::consts::TAU - 1.0)).abs() < 1e-5);
    }
}
