//! One-room, many-eyes read model over [`RoomClock`] and [`Track`].
//!
//! Exposes a single calm snapshot of tracked people and hands (`PeopleSnapshot`, `PersonView`,
//! `HandView`), `/people/...` OSC parameter messages, and camera-disagreement notices. Safety
//! invariant: a track marked [`TrackState::Guessed`], [`TrackState::Gone`], or `count_only`
//! never releases beam dimming early ("when unsure, stay dim").

use crate::vision::clock::room::RoomClock;
use crate::vision::clock::{Sight, Track, TrackState};
use lumap_core::geom::Vec2;
use lumap_core::params::ParamValue;
use std::time::Instant;

/// Minimum disagreement between two cameras (in centimetres) before warning the user.
pub const DISAGREEMENT_THRESHOLD_CM: f64 = 12.0;

/// View of one tracked person (no face, no image, ephemeral visit id only).
#[derive(Debug, Clone, PartialEq)]
pub struct PersonView {
    /// Ephemeral track identifier for this visit.
    pub id: u64,
    /// Sharp position in wall units (metres) for pointing and beam dimming.
    pub sharp: Vec2,
    /// Glided position in wall units (metres) for smooth drawing.
    pub drawn: Vec2,
    /// Estimated velocity in wall units per second.
    pub vel: Vec2,
    /// Lifecycle state (`Seen`, `Guessed`, or `Gone`).
    pub state: TrackState,
    /// Cameras currently confirming or steering this track.
    pub cameras: Vec<String>,
    /// Camera currently steering this track, when a known-delay camera sees it freshly.
    pub steering_camera: Option<String>,
    /// True when only unknown-delay cameras see this person (count only, no wall placement).
    pub count_only: bool,
    /// Estimated distance off the wall in centimetres, when known from stereo/room geometry.
    pub off_wall_cm: Option<f64>,
}

impl PersonView {
    /// Converts a [`Track`] into a [`PersonView`].
    #[must_use]
    pub fn from_track(track: Track) -> Self {
        Self {
            id: track.id,
            sharp: track.sharp,
            drawn: track.drawn,
            vel: track.vel,
            state: track.state,
            cameras: track.cameras,
            steering_camera: track.steering_camera,
            count_only: track.count_only,
            off_wall_cm: None,
        }
    }

    /// True when the track is not freshly confirmed by a known-delay camera.
    /// Callers must treat unsure tracks as still present for beam dimming.
    #[must_use]
    pub const fn is_unsure(&self) -> bool {
        !matches!(self.state, TrackState::Seen) || self.count_only
    }
}

/// View of one tracked hand (ephemeral visit id only).
#[derive(Debug, Clone, PartialEq)]
pub struct HandView {
    /// Ephemeral track identifier for this visit.
    pub id: u64,
    /// Sharp position in wall units (metres) for pointing and beam dimming.
    pub sharp: Vec2,
    /// Glided position in wall units (metres) for smooth drawing.
    pub drawn: Vec2,
    /// Estimated velocity in wall units per second.
    pub vel: Vec2,
    /// Lifecycle state (`Seen`, `Guessed`, or `Gone`).
    pub state: TrackState,
    /// Cameras currently confirming or steering this hand.
    pub cameras: Vec<String>,
    /// Camera currently steering this hand, when a known-delay camera sees it freshly.
    pub steering_camera: Option<String>,
    /// True when only unknown-delay cameras see this hand.
    pub count_only: bool,
}

impl HandView {
    /// Converts a [`Track`] into a [`HandView`].
    #[must_use]
    pub fn from_track(track: Track) -> Self {
        Self {
            id: track.id,
            sharp: track.sharp,
            drawn: track.drawn,
            vel: track.vel,
            state: track.state,
            cameras: track.cameras,
            steering_camera: track.steering_camera,
            count_only: track.count_only,
        }
    }

    /// True when the hand is not freshly confirmed by a known-delay camera.
    #[must_use]
    pub const fn is_unsure(&self) -> bool {
        !matches!(self.state, TrackState::Seen) || self.count_only
    }
}

/// Snapshot of tracked people, hands, and any camera disagreement notice at one instant.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PeopleSnapshot {
    /// Active person (or light-proxy) tracks.
    pub people: Vec<PersonView>,
    /// Active hand tracks.
    pub hands: Vec<HandView>,
    /// Largest cross-camera disagreement in centimetres, when two known-delay cameras disagree.
    pub disagreement_cm: Option<f64>,
    /// Plain-English notice for Rig/status when `disagreement_cm` reaches the threshold.
    pub disagreement_notice: Option<String>,
}

impl PeopleSnapshot {
    /// Builds a [`PeopleSnapshot`] from raw [`Track`] lists and an optional disagreement reading.
    #[must_use]
    pub fn from_tracks(
        people: Vec<Track>,
        hands: Vec<Track>,
        disagreement_cm: Option<f64>,
    ) -> Self {
        let disagreement_notice = disagreement_cm.and_then(disagreement_sentence);
        Self::from_tracks_with_notice(people, hands, disagreement_cm, disagreement_notice)
    }

    /// Builds a [`PeopleSnapshot`] with a caller-supplied disagreement sentence (for example from
    /// [`lumap_vision::many_eyes::DisagreementTracker`]).
    #[must_use]
    pub fn from_tracks_with_notice(
        people: Vec<Track>,
        hands: Vec<Track>,
        disagreement_cm: Option<f64>,
        disagreement_notice: Option<String>,
    ) -> Self {
        Self {
            people: people.into_iter().map(PersonView::from_track).collect(),
            hands: hands.into_iter().map(HandView::from_track).collect(),
            disagreement_cm,
            disagreement_notice,
        }
    }

    /// True while beam dimming must stay held: any `Seen`, `Guessed`, or still-retained `Gone`
    /// person track keeps the room dim ("when unsure, stay dim").
    #[must_use]
    pub fn keep_dimmed(&self) -> bool {
        !self.people.is_empty()
    }

    /// Count of person tracks that are `Guessed`, `Gone`, or `count_only`.
    #[must_use]
    pub fn unsure_count(&self) -> usize {
        self.people.iter().filter(|p| p.is_unsure()).count()
    }
}

/// Reads the current [`PeopleSnapshot`] from a projector wall's [`RoomClock`] at `now`.
///
/// Slice 1 exposes [`RoomClock::lights`] as `people` (the room's tracked presence proxies) and
/// [`RoomClock::hands`] as `hands` until a dedicated person-body detector feeds `RoomClock`.
#[must_use]
pub fn people_from_clock(clock: &mut RoomClock, now: Instant) -> PeopleSnapshot {
    let people = clock.lights(now);
    let hands = clock.hands(now);
    PeopleSnapshot::from_tracks(people, hands, None)
}

/// Reads only the current tracked hands from a projector wall's [`RoomClock`] at `now`.
#[must_use]
pub fn hands_from_clock(clock: &mut RoomClock, now: Instant) -> Vec<HandView> {
    clock
        .hands(now)
        .into_iter()
        .map(HandView::from_track)
        .collect()
}

/// Returns the plain-English camera disagreement sentence when `cm` reaches
/// [`DISAGREEMENT_THRESHOLD_CM`], else `None`.
#[must_use]
pub fn disagreement_sentence(cm: f64) -> Option<String> {
    if !cm.is_finite() || cm < DISAGREEMENT_THRESHOLD_CM {
        return None;
    }
    Some(format!("Two cameras disagree by {cm:.0} cm."))
}

/// Computes the largest pairwise disagreement (in centimetres) between known-delay sights from
/// distinct cameras within the same moment, returning `None` when fewer than two cameras report.
#[must_use]
pub fn sight_disagreement_cm(sights: &[Sight]) -> Option<f64> {
    let mut worst: Option<f64> = None;
    for (i, a) in sights.iter().enumerate() {
        if !a.delay_known {
            continue;
        }
        for b in sights.iter().skip(i + 1) {
            if !b.delay_known || a.camera == b.camera {
                continue;
            }
            let dist_cm = a.pos.distance(b.pos) * 100.0;
            worst = Some(worst.map_or(dist_cm, |prev| prev.max(dist_cm)));
        }
    }
    worst
}

/// Formats OSC parameter updates for `snap`:
/// `/people/count`, and for each person (1-based) `/people/<n>/x`, `/people/<n>/y`, plus
/// `/people/<n>/off_wall_cm` when known.
#[must_use]
pub fn people_osc_messages(snap: &PeopleSnapshot) -> Vec<(String, ParamValue)> {
    let mut out = Vec::with_capacity(1 + snap.people.len() * 3);
    out.push((
        "/people/count".to_string(),
        ParamValue::Number(snap.people.len() as f64),
    ));
    for (idx, person) in snap.people.iter().enumerate() {
        let n = idx + 1;
        out.push((format!("/people/{n}/x"), ParamValue::Number(person.drawn.x)));
        out.push((format!("/people/{n}/y"), ParamValue::Number(person.drawn.y)));
        if let Some(cm) = person.off_wall_cm.filter(|v| v.is_finite()) {
            out.push((format!("/people/{n}/off_wall_cm"), ParamValue::Number(cm)));
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn track(id: u64, x: f64, y: f64, state: TrackState, count_only: bool) -> Track {
        Track {
            id,
            sharp: Vec2::new(x, y),
            drawn: Vec2::new(x + 0.02, y),
            vel: Vec2::ZERO,
            last_taken: 1.0,
            last_arrived: 1.1,
            state,
            cameras: vec!["cam-a".into()],
            steering_camera: (!count_only).then(|| "cam-a".into()),
            count_only,
            delay_hints: Vec::new(),
        }
    }

    fn sight(camera: &str, x: f64, y: f64, delay_known: bool) -> Sight {
        Sight {
            camera: camera.into(),
            taken: 1.0,
            spread: 0.02,
            arrived: 1.1,
            delay_known,
            pos: Vec2::new(x, y),
            error: 0.05,
            trust: 1.0,
            shadow_id: None,
        }
    }

    #[test]
    fn empty_clock_produces_empty_snapshot_without_holding_dimming() {
        let mut clock = RoomClock::default();
        let now = Instant::now();
        let snap = people_from_clock(&mut clock, now);
        assert!(snap.people.is_empty());
        assert!(snap.hands.is_empty());
        assert!(!snap.keep_dimmed());
        assert_eq!(snap.unsure_count(), 0);
        assert!(hands_from_clock(&mut clock, now).is_empty());
        assert_eq!(
            people_osc_messages(&snap),
            vec![("/people/count".into(), ParamValue::Number(0.0))]
        );
    }

    #[test]
    fn single_camera_seen_track_exposes_sharp_and_drawn_and_osc_messages() {
        let mut snap = PeopleSnapshot::from_tracks(
            vec![track(1, 1.2, 0.8, TrackState::Seen, false)],
            vec![track(7, 0.9, 0.5, TrackState::Seen, false)],
            None,
        );
        snap.people[0].off_wall_cm = Some(42.0);
        assert!(snap.keep_dimmed());
        assert_eq!(snap.unsure_count(), 0);
        assert_eq!(snap.people[0].sharp, Vec2::new(1.2, 0.8));
        assert_eq!(snap.people[0].drawn, Vec2::new(1.22, 0.8));
        assert_eq!(snap.hands.len(), 1);
        assert!(!snap.hands[0].is_unsure());

        let msgs = people_osc_messages(&snap);
        assert_eq!(
            msgs,
            vec![
                ("/people/count".into(), ParamValue::Number(1.0)),
                ("/people/1/x".into(), ParamValue::Number(1.22)),
                ("/people/1/y".into(), ParamValue::Number(0.8)),
                ("/people/1/off_wall_cm".into(), ParamValue::Number(42.0)),
            ]
        );
    }

    #[test]
    fn guessed_gone_and_count_only_tracks_never_release_beam_dimming() {
        let snap = PeopleSnapshot::from_tracks(
            vec![
                track(1, 0.5, 0.5, TrackState::Guessed, false),
                track(2, 1.0, 0.5, TrackState::Gone, false),
                track(3, 1.5, 0.5, TrackState::Seen, true),
            ],
            vec![track(9, 0.5, 0.5, TrackState::Guessed, false)],
            None,
        );
        assert!(snap.keep_dimmed(), "unsure tracks must keep dimming held");
        assert_eq!(snap.unsure_count(), 3);
        assert!(snap.hands[0].is_unsure());
        // OSC omits off_wall_cm when unknown.
        let msgs = people_osc_messages(&snap);
        assert!(!msgs.iter().any(|(addr, _)| addr.ends_with("/off_wall_cm")));
    }

    #[test]
    fn two_cameras_agreeing_stay_quiet_and_disagreeing_emit_plain_notice() {
        let agree = [
            sight("cam-a", 1.0, 1.0, true),
            sight("cam-b", 1.08, 1.0, true),
        ];
        let d_agree = sight_disagreement_cm(&agree).unwrap();
        assert!(d_agree < DISAGREEMENT_THRESHOLD_CM);
        assert!(disagreement_sentence(d_agree).is_none());

        let disagree = [
            sight("cam-a", 1.0, 1.0, true),
            sight("cam-b", 1.18, 1.0, true),
            sight("cam-unknown", 9.0, 9.0, false),
            sight("cam-a", 1.05, 1.0, true),
        ];
        let d_bad = sight_disagreement_cm(&disagree).unwrap();
        assert!((d_bad - 18.0).abs() < 1e-6, "got {d_bad}");
        let snap = PeopleSnapshot::from_tracks(Vec::new(), Vec::new(), Some(d_bad));
        assert_eq!(
            snap.disagreement_notice.as_deref(),
            Some("Two cameras disagree by 18 cm.")
        );
        let custom = PeopleSnapshot::from_tracks_with_notice(
            Vec::new(),
            Vec::new(),
            Some(12.0),
            Some("Two cameras disagree by 12 cm near the door. Check them.".into()),
        );
        assert_eq!(
            custom.disagreement_notice.as_deref(),
            Some("Two cameras disagree by 12 cm near the door. Check them.")
        );
    }
}
