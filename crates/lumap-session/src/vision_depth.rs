//! Independent depth-bridge polling and safe webcam/depth presence joining.
//!
//! Keeps the 1.5 s depth watchdog ticking even when the webcam sends no frames (or duplicates),
//! and joins depth presence with webcam presence so an empty or stale depth mask can never erase
//! a person the webcam sees or falsely clear `cannot_see`.

use super::{DepthBridgeReceiver, Duration, PoisonError, RoomMotion, Vec2, VisionDetectors};

/// How often the worker polls the depth bridge when no webcam frame arrives.
pub(super) const DEPTH_POLL_EVERY: Duration = Duration::from_millis(20);

/// Joins webcam presence with optional non-empty depth presence.
///
/// An empty (`energy <= 0.0`) or absent depth reading leaves the webcam's `presence` and
/// `cannot_see` untouched. A non-empty depth reading clears `cannot_see` and combines via `max`
/// energy (keeping the stronger reading's centroid, falling back to the other).
pub(super) fn join_presence(
    wants_presence: bool,
    webcam_presence: Option<RoomMotion>,
    webcam_cannot_see: bool,
    depth_presence: Option<(f64, Option<Vec2>)>,
) -> (Option<RoomMotion>, bool) {
    let Some((depth_energy, depth_centre)) =
        depth_presence.filter(|(e, _)| e.is_finite() && *e > 0.0)
    else {
        return (
            if wants_presence {
                webcam_presence
            } else {
                None
            },
            webcam_cannot_see,
        );
    };
    let joined = if wants_presence {
        let motion = match webcam_presence {
            Some(cam) => {
                let energy = cam.energy.max(depth_energy);
                let centre = if depth_energy >= cam.energy {
                    depth_centre.or(cam.centre)
                } else {
                    cam.centre.or(depth_centre)
                };
                RoomMotion { energy, centre }
            }
            None => RoomMotion {
                energy: depth_energy,
                centre: depth_centre,
            },
        };
        Some(motion)
    } else {
        None
    };
    (joined, false)
}

/// Polls the attached depth bridge receiver (if any) and ticks the 1.5 s watchdog at `t`.
pub(super) fn poll_depth_bridge(det: &mut VisionDetectors<'_>, t: f64) {
    let poll = det
        .shared
        .depth_bridge
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_deref()
        .map(DepthBridgeReceiver::poll)
        .unwrap_or_default();
    if det
        .depth
        .poll_raw(poll.latest_frame.as_deref(), &poll.osc_packets, t)
    {
        log::info!("{}", det.depth.status_text());
    }
}

/// Polls depth and advances its watchdog on its own clock (`now_s`) without requiring a webcam
/// frame. Publishes into `det.shared.seen` whenever depth state changes.
pub(super) fn poll_depth_at(
    det: &mut VisionDetectors<'_>,
    wants_presence: bool,
    now_s: f64,
) -> bool {
    let before = det.depth.report();
    poll_depth_bridge(det, now_s);
    let after = det.depth.report();
    if after == before {
        return false;
    }
    let (presence, cannot_see) = join_presence(
        wants_presence,
        det.webcam_presence,
        det.webcam_cannot_see,
        det.depth.fallback_presence(),
    );
    let mut seen = det
        .shared
        .seen
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    seen.depth = after;
    seen.cannot_see = cannot_see;
    if wants_presence {
        seen.presence = presence;
    }
    true
}
