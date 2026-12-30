//! Judging people's shadows in each camera picture, and taking one once it holds still.
//!
//! A shadow is a place the camera sees darker than the projector's picture says it should be.
//! The picture it is judged against is the one the projector showed when the camera took its
//! picture (see `lumap_vision::expect`), so a phone camera that runs late still finds the right
//! wall. A moving picture can still leave a stray dark patch for a frame or two; an effect that
//! takes somebody's shadow waits for it to keep its shape for about a second
//! ([`shadow::ShadowCatcher`]), and nothing moving ever stays that still.

use super::{Seen, ShadowInput};
use lumap_vision::expect::{Expect, ExpectedRange};
use lumap_vision::shadow::{self, ShadowCatcher};
use lumap_vision::what_is_it::{FrameInput, WallClassifier};
use lumap_vision::Gray;
use std::collections::HashMap;
use std::sync::Arc;

impl Seen {
    /// True while any projector reports a global room-light or exposure jump (`> 60%`).
    #[must_use]
    pub fn light_changed(&self) -> bool {
        self.cell_shares.values().any(|s| s.light_changed)
    }

    /// True when any projector's wall picture is too dark (`E - B < 18`) to judge shadows.
    #[must_use]
    pub fn too_dark_for_shadow(&self) -> bool {
        self.cell_shares.values().any(|s| s.too_dark)
    }
}

/// Each projector's shadow catcher and wall classifier, by projector id.
#[derive(Debug, Default)]
pub(crate) struct Shadows {
    catchers: HashMap<String, ShadowCatcher>,
    classifiers: HashMap<String, WallClassifier>,
}

impl Shadows {
    /// Judges camera picture `grey` for the shadows of every projector in `wants`, taken at
    /// `t` seconds (the worker's clock, when the picture was taken), and puts this picture's
    /// shadows and every shadow that has held still into `report`. `expected` is what `expect`
    /// worked out the camera should see now, when it knows.
    pub(crate) fn judge(
        &mut self,
        grey: &Gray,
        (expect, expected): (&Expect, Option<&ExpectedRange>),
        wants: &[ShadowInput],
        t: f64,
        report: &mut Seen,
    ) {
        self.catchers
            .retain(|id, _| wants.iter().any(|s| &s.projector == id));
        self.classifiers
            .retain(|id, _| wants.iter().any(|s| &s.projector == id));
        let depth_gray = report
            .depth
            .mask
            .as_deref()
            .filter(|_| report.depth.active)
            .map(|m| m.to_gray(grey.width, grey.height));
        for s in wants {
            if s.white.width != grey.width || s.white.height != grey.height {
                continue;
            }
            let mut mask = match expected {
                Some(exp) if expect.has_projector(&s.projector) => {
                    let clf = self
                        .classifiers
                        .entry(s.projector.clone())
                        .or_insert_with(|| WallClassifier::new(&s.white, &s.black));
                    if !clf.matches_size(grey.width, grey.height) {
                        *clf = WallClassifier::new(&s.white, &s.black);
                    }
                    let judged = clf.classify(&FrameInput {
                        observed: grey,
                        expected_lo: &exp.lo,
                        expected_hi: &exp.hi,
                        reach: &exp.reach,
                        gain: exp.gain,
                        offset: exp.offset,
                        t_secs: t,
                        person_mask: depth_gray.as_ref(),
                    });
                    report
                        .cell_shares
                        .insert(s.projector.clone(), judged.shares);
                    if let Some(notice) = judged.furniture_added {
                        report.furniture_notices.push((s.projector.clone(), notice));
                    }
                    judged.people_mask
                }
                _ => {
                    let settings = shadow::ShadowSettings::default();
                    let expected = shadow::expected(&s.white, &s.black, &s.projected);
                    shadow::mask(grey, &expected, &settings)
                }
            };
            if let Some(dg) = &depth_gray {
                for (dst, &src) in mask.data.iter_mut().zip(&dg.data) {
                    if src > 0 {
                        *dst = 255;
                    }
                }
            }
            let catcher = self.catchers.entry(s.projector.clone()).or_default();
            if let Some(caught) = catcher.push_mask(&mask, t) {
                report
                    .caught
                    .insert(s.projector.clone(), Arc::new(caught.clone()));
            }
            report.shadows.insert(s.projector.clone(), Arc::new(mask));
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_vision::correspondence::Correspondence;
    use lumap_vision::expect::{ScanView, SHOWN_H, SHOWN_W};

    /// A camera that sees the projector's frame pixel for pixel, white at 210 and black at 20.
    fn scan(w: u32, h: u32) -> ScanView {
        let proj = (0..h)
            .flat_map(|y| (0..w).map(move |x| [x as f32 + 0.5, y as f32 + 0.5]))
            .collect();
        ScanView {
            corr: Arc::new(Correspondence {
                cam_w: w,
                cam_h: h,
                proj_w: w,
                proj_h: h,
                proj,
                confidence: vec![255; (w * h) as usize],
                band: Vec::new(),
            }),
            white: Arc::new(Gray::from_fn(w, h, |_, _| 210)),
            black: Arc::new(Gray::from_fn(w, h, |_, _| 20)),
        }
    }

    /// A bright bar sweeping to and fro across a dim wall.
    fn moving(w: u32, h: u32, t: f64) -> Gray {
        let cx = ((t * 0.9).sin() * 0.5 + 0.5) * f64::from(w);
        Gray::from_fn(w, h, |x, _| {
            let near = 1.0 - ((f64::from(x) - cx).abs() / 24.0).min(1.0);
            (60.0 + near * 180.0) as u8
        })
    }

    /// What the camera sees of `shown`, a little over-exposed, at black level where somebody
    /// stands in the light (`person`: x0, y0, x1, y1).
    fn camera(view: &ScanView, shown: &Gray, person: Option<(u32, u32, u32, u32)>) -> Gray {
        let gain = 1.15;
        Gray::from_fn(view.white.width, view.white.height, |x, y| {
            let b = f64::from(view.black.get(x, y));
            if let Some((x0, y0, x1, y1)) = person {
                if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
                    return (b * gain).clamp(0.0, 255.0) as u8;
                }
            }
            let w = f64::from(view.white.get(x, y));
            let s = f64::from(shown.get(x, y)) / 255.0;
            ((b + (w - b) * s) * gain).clamp(0.0, 255.0) as u8
        })
    }

    #[test]
    fn a_camera_one_and_a_half_seconds_late_takes_only_the_shadow_that_stands_still() {
        let (w, h) = (SHOWN_W, SHOWN_H);
        let view = scan(w, h);
        let mut expect = Expect::new();
        expect.set_scan("left", view.clone(), None);
        let wants = [ShadowInput {
            projector: "left".into(),
            white: Arc::clone(&view.white),
            black: Arc::clone(&view.black),
            projected: Arc::new(Gray::new(w, h)),
            paint: Vec::new(),
        }];
        let mut shadows = Shadows::default();
        let delay = 1.5;
        let dt = 0.05;
        // The worker dates a picture to when it was taken, never earlier than the last.
        let mut taken = 0.0_f64;
        // Runs the worker's steps for the camera picture that arrives at `t`.
        let mut frame = |t: f64, person: Option<(u32, u32, u32, u32)>| {
            expect.push_shown("left", &moving(w, h, t), t);
            let t_cap = t - delay;
            let who = person.filter(|_| t_cap >= 4.05);
            let grey = camera(&view, &moving(w, h, t_cap.max(0.0)), who);
            let expected = expect.observe(&grey, t);
            taken = taken.max(t_cap.max(0.0));
            let mut report = Seen::default();
            shadows.judge(
                &grey,
                (&expect, expected.as_ref()),
                &wants,
                taken,
                &mut report,
            );
            assert!(report.shadows.contains_key("left"), "judged at {t:.2}");
            report.caught.remove("left")
        };
        // Four seconds of a moving picture with nobody there: nothing is taken.
        for k in 0..=80 {
            let t = f64::from(k) * dt;
            assert!(
                frame(t, None).is_none(),
                "a false shadow was taken at {t:.2}"
            );
        }
        // From 4.05 s somebody stands still; the camera shows them 1.5 s later.
        let person = (64, 25, 84, 75);
        let mut first = None;
        for k in 81..=160 {
            let t = f64::from(k) * dt;
            if let Some(caught) = frame(t, Some(person)) {
                if first.is_none() {
                    first = Some(t);
                    assert_eq!(caught.get(74, 50), 255, "the shadow is taken");
                    assert_eq!(caught.get(15, 15), 0, "and nothing where nobody stands");
                }
            }
        }
        let first = first.unwrap_or_else(|| panic!("the still shadow was never taken"));
        let after = first - (4.05 + delay);
        assert!(
            (0.9..=1.2).contains(&after),
            "taken {after:.3} s after the camera showed it"
        );
    }

    #[test]
    fn a_projector_nobody_watches_any_more_forgets_its_shadow() {
        let mut shadows = Shadows::default();
        let (w, h) = (40, 30);
        let still = Gray::from_fn(w, h, |x, y| {
            if (10..20).contains(&x) && (5..25).contains(&y) {
                20
            } else {
                200
            }
        });
        let wants = [ShadowInput {
            projector: "left".into(),
            white: Arc::new(Gray::from_fn(w, h, |_, _| 210)),
            black: Arc::new(Gray::from_fn(w, h, |_, _| 20)),
            projected: Arc::new(Gray::from_fn(w, h, |_, _| 230)),
            paint: Vec::new(),
        }];
        let expect = Expect::new();
        let mut caught = false;
        for k in 0..30 {
            let mut report = Seen::default();
            let t = f64::from(k) * 0.05;
            shadows.judge(&still, (&expect, None), &wants, t, &mut report);
            caught |= report.caught.contains_key("left");
        }
        assert!(caught, "a shadow that holds still for a second is taken");
        let mut report = Seen::default();
        shadows.judge(&still, (&expect, None), &[], 2.0, &mut report);
        assert!(shadows.catchers.is_empty() && report.caught.is_empty());
        assert!(shadows.classifiers.is_empty());
    }

    #[test]
    fn sunset_and_lamp_through_vision_judge_emit_no_shadow_events() {
        let (w, h) = (SHOWN_W, SHOWN_H);
        let view = scan(w, h);
        let mut expect = Expect::new();
        expect.set_scan("left", view.clone(), None);
        expect.push_shown("left", &Gray::from_fn(w, h, |_, _| 134), 0.0);
        let wants = [ShadowInput {
            projector: "left".into(),
            white: Arc::clone(&view.white),
            black: Arc::clone(&view.black),
            projected: Arc::new(Gray::new(w, h)),
            paint: Vec::new(),
        }];
        let mut shadows = Shadows::default();
        let exp = ExpectedRange {
            width: w,
            height: h,
            lo: vec![120; (w * h) as usize],
            hi: vec![120; (w * h) as usize],
            reach: vec![true; (w * h) as usize],
            gain: 1.0,
            offset: 0.0,
        };
        // Three hours of sunset (+120 grey levels gradually).
        for step in 0..=1080 {
            let t = f64::from(step) * 10.0;
            let level = (120.0 + 120.0 * (t / 10_800.0)).clamp(0.0, 255.0) as u8;
            let grey = Gray::from_fn(w, h, |_, _| level);
            let mut report = Seen::default();
            shadows.judge(&grey, (&expect, Some(&exp)), &wants, t, &mut report);
            assert!(report.caught.is_empty(), "sunset shadow at t={t}");
            assert!(
                report
                    .shadows
                    .get("left")
                    .is_some_and(|m| m.data.iter().all(|&p| p == 0)),
                "sunset mask lit at t={t}"
            );
        }
        // Lamp jump on a fresh classifier: settles within 2 s with zero shadows.
        let mut lamp_shadows = Shadows::default();
        let lamp = Gray::from_fn(w, h, |_, _| 180);
        let mut r0 = Seen::default();
        lamp_shadows.judge(&lamp, (&expect, Some(&exp)), &wants, 0.0, &mut r0);
        assert!(r0.light_changed());
        assert!(r0.caught.is_empty());
        let mut r1 = Seen::default();
        lamp_shadows.judge(&lamp, (&expect, Some(&exp)), &wants, 1.1, &mut r1);
        assert!(!r1.light_changed());
        assert!(r1.caught.is_empty());
        let mut r2 = Seen::default();
        lamp_shadows.judge(&lamp, (&expect, Some(&exp)), &wants, 2.0, &mut r2);
        assert!(!r2.light_changed());
        assert!(r2
            .shadows
            .get("left")
            .is_some_and(|m| m.data.iter().all(|&p| p == 0)));
    }
}
