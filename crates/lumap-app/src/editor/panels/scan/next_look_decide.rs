//! What a finished scan says about another look: that one was enough, where to stand for the next
//! one and what it brings, or that no photo would help and what does.
//!
//! Where to stand is worked out by [`lumap_vision::next_place`] from the maps of every camera
//! that took part. This adds what the scan knows besides: what is in the picture by name, and
//! which of it has corners in doubt.

use lumap_core::geom::Vec2;
use lumap_session::scan::ScanData;
use lumap_vision::correspondence::{pixel_near, Correspondence};
use lumap_vision::depth::JUMP as STEP_JUMP;
use lumap_vision::next_look::{
    FLAT_ENOUGH_MSG, FLAT_EXPLAINED_MIN, MAX_CONFIDENT_CORNER_PX, SURE_ENOUGH_MSG,
};
use lumap_vision::next_place::{next_place, stood_at, Next, Place, Thing};

/// From this share of the readings lying on one plane, the room is one flat wall.
const FLAT: f64 = FLAT_EXPLAINED_MIN;
/// A corner known to within this many camera pixels is sure.
const SURE_PX: f64 = MAX_CONFIDENT_CORNER_PX;
/// The doubt of a corner with no reading near it, in camera pixels.
const NO_READING_PX: f64 = 4.0;
/// How far from a corner a reading still tells where it is, as a share of the picture's width.
const NEAR: f64 = 0.015;

/// What a finished scan says about another look.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Advice {
    /// Every part of the picture was read and every corner is sure.
    Enough {
        /// The room is one flat wall.
        flat: bool,
    },
    /// Another look from this place brings what is missing.
    Go(Place),
    /// Something is missing that no photo would bring: what, in words.
    ByHand(String),
}

impl Advice {
    /// The advice as a person would say it.
    pub(super) fn says(&self) -> String {
        match self {
            Self::Enough { flat: true } => FLAT_ENOUGH_MSG.into(),
            Self::Enough { flat: false } => SURE_ENOUGH_MSG.into(),
            Self::Go(place) => place.say(),
            Self::ByHand(why) => why.clone(),
        }
    }
}

/// What `scan` says, its found surfaces being called `labels`.
pub(super) fn advise(scan: &ScanData, labels: &[String]) -> Advice {
    let looks: Vec<&Correspondence> = std::iter::once(&scan.corr)
        .chain(scan.views.values().map(|view| &view.corr))
        .collect();
    let mut things = Vec::with_capacity(scan.found.len());
    let mut unsure = Vec::new();
    for (i, surface) in scan.found.iter().enumerate() {
        let thing = Thing {
            name: labels.get(i).unwrap_or(&surface.label).clone(),
            outline: surface.points.clone(),
        };
        if doubt_px(scan, &surface.points) >= SURE_PX {
            unsure.push(thing.clone());
        }
        things.push(thing);
    }
    let next = next_place(&looks, stood_at(&scan.corr), &things, &unsure);
    of(next, flat_share(scan))
}

/// The advice for what the looks ask for, in a room of which `flat` lies on one plane.
fn of(next: Next, flat: f64) -> Advice {
    match next {
        Next::Enough => Advice::Enough { flat: flat >= FLAT },
        Next::Go(place) => Advice::Go(place),
        Next::ByHand(why) => Advice::ByHand(why),
    }
}

/// The share of the readings that lie on the main wall.
fn flat_share(scan: &ScanData) -> f64 {
    let Some(wall) = &scan.wall else {
        return 0.0;
    };
    let corr = &scan.corr;
    let widest = f64::from(corr.proj_w.max(corr.proj_h));
    let least = (0.006 * widest).max(2.0);
    let (mut all, mut on) = (0usize, 0usize);
    for y in (0..corr.cam_h).step_by((corr.cam_h / 30).max(1) as usize) {
        for x in (0..corr.cam_w).step_by((corr.cam_w / 40).max(1) as usize) {
            let Some(p) = corr.get(x, y) else {
                continue;
            };
            let band = corr.band((y * corr.cam_w + x) as usize);
            let far = least.max(Correspondence::band_tolerance(band));
            let at = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            all += 1;
            on += usize::from(wall.to_projector(at).is_some_and(|q| q.distance(p) <= far));
        }
    }
    on as f64 / all.max(1) as f64
}

/// How unsure the least sure of `corners` (projector pixels) is, in camera pixels: how coarse
/// the reading there is, and how far the room steps back right at it, where the reading may be
/// the wall behind.
fn doubt_px(scan: &ScanData, corners: &[Vec2]) -> f64 {
    let corr = &scan.corr;
    let to_camera = f64::from(corr.cam_w.max(1)) / f64::from(corr.proj_w.max(1));
    let to_camera = to_camera.clamp(0.1, 4.0);
    let own = (scan.stats.lens).map_or(0.35, |lens| lens.rms_after.clamp(0.1, 4.0));
    let mut worst = own;
    for corner in corners {
        let Some(at) = reading_near(scan, *corner) else {
            worst = worst.max(NO_READING_PX);
            continue;
        };
        let x = (at.x.max(0.0) as u32).min(corr.cam_w.saturating_sub(1));
        let y = (at.y.max(0.0) as u32).min(corr.cam_h.saturating_sub(1));
        let idx = (y * corr.cam_w + x) as usize;
        let band = corr.band(idx);
        let sigma = scan
            .light
            .has_errors((corr.cam_w, corr.cam_h))
            .then(|| scan.light.error_at(corr, idx))
            .flatten()
            .filter(|e| e.kind() != lumap_vision::reading_error::KIND_OLD)
            .map_or_else(
                || Correspondence::band_sigma(band),
                |e| e.sigma[0].max(e.sigma[1]),
            );
        let coarse = sigma * to_camera * 0.25;
        let step = (scan.steps.at(at).map(f64::from))
            .filter(|jump| *jump >= STEP_JUMP)
            .map_or(0.0, |jump| (jump * to_camera * 0.15).min(4.0));
        worst = worst.max(own + coarse + step);
    }
    worst
}

/// Where the camera sees projector pixel `p`, or the closest one near it that was read. The
/// picture's own rim is often a pixel short.
fn reading_near(scan: &ScanData, p: Vec2) -> Option<Vec2> {
    let reach = (f64::from(scan.corr.proj_w.max(1)) * NEAR).max(2.0);
    let around = [-1.0, -0.5, 0.0, 0.5, 1.0];
    let mut spots: Vec<Vec2> = around
        .iter()
        .flat_map(|dy| around.iter().map(move |dx| Vec2::new(*dx, *dy)))
        .collect();
    spots.sort_by(|a, b| a.x.hypot(a.y).total_cmp(&b.x.hypot(b.y)));
    spots.into_iter().find_map(|off| {
        let (x, y) = pixel_near(p + off * reach, scan.corr.proj_w, scan.corr.proj_h);
        scan.map.get(x, y)
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_session::scan::leaning_scan;
    use lumap_vision::find::{Suggestion, SuggestionKind};
    use lumap_vision::next_place::Stand;

    #[test]
    fn a_flat_wall_read_all_over_was_enough() {
        let mut scan = leaning_scan("left");
        scan.found.clear();
        let said = advise(&scan, &[]);
        assert_eq!(said, Advice::Enough { flat: true });
        assert_eq!(said.says(), "One look was enough: this wall is flat.");
    }

    #[test]
    fn one_look_is_not_enough_when_a_part_did_not_read() {
        // Something dark hangs in the top right of a flat wall: it gives no light back.
        let mut scan = leaning_scan("left");
        scan.found.clear();
        for p in &mut scan.corr.proj {
            if p[0] > 230.0 && p[0] < 300.0 && p[1] > 12.0 && p[1] < 60.0 {
                *p = [f32::NAN; 2];
            }
        }
        let said = advise(&scan, &[]);
        assert!(matches!(said, Advice::ByHand(_)), "{said:?}");
        assert_eq!(
            said.says(),
            "The top right of the picture did not read: what is there gives too little light \
             back, and another photo would not read it either."
        );
    }

    #[test]
    fn a_corner_nothing_was_read_near_is_set_by_hand_and_said_by_name() {
        let mut scan = leaning_scan("left");
        let corners = [(40.0, 40.0), (250.0, 40.0), (250.0, 150.0), (40.0, 150.0)];
        scan.found = vec![Suggestion {
            kind: SuggestionKind::Quad,
            points: corners.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
            score: 0.9,
            label: "Panel 1".into(),
        }];
        let names = ["Box".to_string()];
        assert_eq!(advise(&scan, &names), Advice::Enough { flat: true });

        // Nothing was read round its bottom right corner.
        for (i, cam) in scan.map.cam.iter_mut().enumerate() {
            if i % 320 > 230 && i / 320 > 130 {
                *cam = [f32::NAN; 2];
            }
        }
        assert_eq!(
            advise(&scan, &names).says(),
            "The edges of Box are not sure, and another photo would not make them surer."
        );
    }

    #[test]
    fn the_words_say_where_to_stand_and_what_it_brings() {
        let place = Place {
            stand: Stand::Left,
            angle: Some(-35.0),
            steps: 2,
            brings: "the shelf's left side".into(),
            share: 0.04,
        };
        assert_eq!(
            of(Next::Go(place), 0.7).says(),
            "Stand about two big steps to the left of where the camera stood, facing the wall. \
             That brings the shelf's left side into view."
        );
        assert_eq!(
            of(Next::Enough, 0.7).says(),
            "One look was enough.",
            "a room with things in it is not called flat"
        );
    }
}
