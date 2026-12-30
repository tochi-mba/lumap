//! Independent depth-bridge polling, safe webcam/depth presence joining, and depth fusion for
//! synthetic hands and polygon zones.
//!
//! Keeps the 1.5 s depth watchdog ticking even when the webcam sends no frames (or duplicates),
//! and joins depth presence with webcam presence so an empty or stale depth mask can never erase
//! a person the webcam sees. When a fresh depth mask is active in a pitch-dark room, it clears
//! `cannot_see` even when the room is empty.

use super::{
    DepthBridgeReceiver, Duration, Instant, PoisonError, RoomMotion, Seen, Vec2, VisionDetectors,
    Wants,
};
use lumap_core::cammap::{Gesture, PRESS_AT};
use lumap_vision::depth_input::BridgeHand;
use lumap_vision::gestures::{pinch_point, GestureReading, HandPose};

/// How often the worker polls the depth bridge when no webcam frame arrives.
pub(super) const DEPTH_POLL_EVERY: Duration = Duration::from_millis(20);
/// Base track ID reserved for synthetic hand poses derived from external depth/skeleton bridges.
pub(super) const DEPTH_HAND_TRACK_BASE: u32 = 0x8000_0000;

/// Joins webcam presence with optional non-empty depth presence.
///
/// An empty (`energy <= 0.0`) or absent depth reading leaves the webcam's `presence` and
/// `cannot_see` untouched. A non-empty depth reading clears `cannot_see` and combines via `max`
/// energy (keeping the stronger reading's centroid, falling back to the other).
#[cfg(test)]
pub(super) fn join_presence(
    wants_presence: bool,
    webcam_presence: Option<RoomMotion>,
    webcam_cannot_see: bool,
    depth_presence: Option<(f64, Option<Vec2>)>,
) -> (Option<RoomMotion>, bool) {
    join_presence_with_mask(
        wants_presence,
        webcam_presence,
        webcam_cannot_see,
        depth_presence,
        false,
    )
}

/// Joins webcam presence with depth presence, clearing `cannot_see` when a fresh depth mask
/// confirms an empty dark room.
pub(super) fn join_presence_with_mask(
    wants_presence: bool,
    webcam_presence: Option<RoomMotion>,
    webcam_cannot_see: bool,
    depth_presence: Option<(f64, Option<Vec2>)>,
    depth_has_fresh_mask: bool,
) -> (Option<RoomMotion>, bool) {
    let Some((depth_energy, depth_centre)) =
        depth_presence.filter(|(e, _)| e.is_finite() && *e > 0.0)
    else {
        let cannot_see = webcam_cannot_see && !depth_has_fresh_mask;
        let presence = if wants_presence {
            if depth_has_fresh_mask && webcam_cannot_see {
                webcam_presence.or(Some(RoomMotion {
                    energy: 0.0,
                    centre: None,
                }))
            } else {
                webcam_presence
            }
        } else {
            None
        };
        return (presence, cannot_see);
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

/// Builds a canonical 21-landmark [`HandPose`] centered at `pos` with palm scale `palm`.
fn synthetic_hand_pose(bh: &BridgeHand, pos: Vec2, palm: f64) -> HandPose {
    let p = |dx: f64, dy: f64| Vec2::new(pos.x + dx * palm, pos.y + dy * palm);
    let (thumb_tip, index_tip) = if bh.pinch {
        (p(-0.02, 0.0), p(0.02, 0.0))
    } else {
        (p(-0.45, -0.10), p(0.25, -0.75))
    };
    let landmarks = [
        p(0.0, 1.0),     // 0: wrist
        p(-0.25, 0.65),  // 1: thumb CMC
        p(-0.38, 0.35),  // 2: thumb MCP
        p(-0.32, 0.12),  // 3: thumb IP
        thumb_tip,       // 4: thumb tip
        p(-0.28, 0.0),   // 5: index MCP
        p(-0.22, -0.30), // 6: index PIP
        p(-0.12, -0.52), // 7: index DIP
        index_tip,       // 8: index tip
        p(0.0, -0.05),   // 9: middle MCP
        p(0.0, -0.38),   // 10: middle PIP
        p(0.0, -0.64),   // 11: middle DIP
        p(0.0, -0.88),   // 12: middle tip
        p(0.25, 0.0),    // 13: ring MCP
        p(0.26, -0.32),  // 14: ring PIP
        p(0.27, -0.56),  // 15: ring DIP
        p(0.28, -0.78),  // 16: ring tip
        p(0.45, 0.12),   // 17: pinky MCP
        p(0.48, -0.16),  // 18: pinky PIP
        p(0.50, -0.38),  // 19: pinky DIP
        p(0.52, -0.58),  // 20: pinky tip
    ];
    HandPose {
        landmarks,
        handedness: 0.5,
        score: f64::from(bh.confidence).clamp(0.0, 1.0),
        track: DEPTH_HAND_TRACK_BASE + bh.id,
        carried: false,
    }
}

/// Fuses active external depth-bridge hands into `report.hands` as synthetic 21-landmark poses
/// when not already matched near an RGB hand, and drives `Gesture::Pinch` when a depth hand leads.
pub(super) fn fuse_depth_hands(report: &mut Seen) {
    report.hands.retain(|h| h.track < DEPTH_HAND_TRACK_BASE);
    if !report.depth.active || report.depth.hands.is_empty() {
        return;
    }
    let (w, h) = (f64::from(report.size.0), f64::from(report.size.1));
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let palm = 0.06 * w.max(h);
    let match_dist = palm * 1.5;
    for bh in &report.depth.hands {
        let pos = Vec2::new(f64::from(bh.x) * w, f64::from(bh.y) * h);
        let matched_rgb = report
            .hands
            .iter()
            .any(|h| h.track < DEPTH_HAND_TRACK_BASE && pinch_point(h).distance(pos) <= match_dist);
        if !matched_rgb {
            report.hands.push(synthetic_hand_pose(bh, pos, palm));
        }
    }
    if let Some(lead) = report
        .hands
        .first()
        .filter(|h| h.track >= DEPTH_HAND_TRACK_BASE)
    {
        let bh_id = lead.track - DEPTH_HAND_TRACK_BASE;
        if let Some(bh) = report.depth.hands.iter().find(|h| h.id == bh_id) {
            let value = if bh.pinch { 1.0 } else { 0.0 };
            if let Some(g) = report
                .gestures
                .iter_mut()
                .find(|g| g.gesture == Gesture::Pinch)
            {
                g.value = value;
            } else {
                report.gestures.push(GestureReading {
                    gesture: Gesture::Pinch,
                    value,
                });
            }
        }
    }
}

/// Combines RGB motion zones with active depth silhouette polygon coverage via `.max(...)`, and
/// includes silhouette-occupied zones in `report.staying`.
pub(super) fn fuse_depth_zones(report: &mut Seen, zones: &[(String, Vec<Vec2>, f64)]) {
    if !report.depth.active || zones.is_empty() {
        return;
    }
    let Some(mask) = report.depth.mask.as_deref() else {
        return;
    };
    for (id, poly, sens) in zones {
        let cov = mask.zone_coverage(poly, *sens);
        if let Some((_, val)) = report.zones.iter_mut().find(|(zid, _)| zid == id) {
            *val = (*val).max(cov);
        } else {
            report.zones.push((id.clone(), cov));
        }
        if cov >= PRESS_AT && !report.staying.iter().any(|s| s == id) {
            report.staying.push(id.clone());
        }
    }
}

/// Applies depth zone, hand, and presence fusion to `report` at the end of a vision frame.
pub(super) fn finalize_depth_fusion(
    det: &mut VisionDetectors<'_>,
    report: &mut Seen,
    wants: &Wants,
) {
    fuse_depth_zones(report, &wants.zones);
    fuse_depth_hands(report);
    det.webcam_presence = report.presence;
    det.webcam_cannot_see = report.cannot_see;
    let has_fresh_mask = report.depth.active && report.depth.mask.is_some();
    let (joined_presence, joined_cannot_see) = join_presence_with_mask(
        wants.presence,
        det.webcam_presence,
        det.webcam_cannot_see,
        det.depth.fallback_presence(),
        has_fresh_mask,
    );
    report.presence = joined_presence;
    report.cannot_see = joined_cannot_see;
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

/// Polls depth at most every [`DEPTH_POLL_EVERY`] and updates `depth_polled` when it runs.
pub(super) fn maybe_poll_depth_at(
    det: &mut VisionDetectors<'_>,
    depth_polled: &mut Instant,
    wants_presence: bool,
    now_s: f64,
) {
    if depth_polled.elapsed() >= DEPTH_POLL_EVERY {
        *depth_polled = Instant::now();
        poll_depth_at(det, wants_presence, now_s);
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
        if after.active {
            let mut seen = det
                .shared
                .seen
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            seen.changed = Some(Instant::now());
        }
        return false;
    }
    let has_fresh_mask = after.active && after.mask.is_some();
    let (presence, cannot_see) = join_presence_with_mask(
        wants_presence,
        det.webcam_presence,
        det.webcam_cannot_see,
        det.depth.fallback_presence(),
        has_fresh_mask,
    );
    let mut seen = det
        .shared
        .seen
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let active = after.active;
    seen.depth = after;
    seen.cannot_see = cannot_see;
    if active {
        let now = Instant::now();
        seen.at = Some(now);
        seen.changed = Some(now);
    }
    if wants_presence {
        seen.presence = presence;
    }
    fuse_depth_hands(&mut seen);
    true
}
