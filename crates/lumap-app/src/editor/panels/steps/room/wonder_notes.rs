//! What the panel of a room wonder (Rising tide to Thunderstorm) says beside its settings:
//! what game controllers do in it, and what the scan lacks that it would draw on.

use crate::editor::scan::ScanData;
use lumap_core::project::RoomEffect;
use lumap_vision::room_features::FeatureKind;

/// What located controllers do in `effect`, when it is one of the wonders and they do
/// something.
pub(super) fn controllers(effect: RoomEffect) -> Option<&'static str> {
    Some(match effect {
        RoomEffect::Tide => "Water rises under each controller. A trigger starts a flood.",
        RoomEffect::Blueprint => {
            "Each controller is measured to the nearest edge. A trigger starts a new drawing."
        }
        RoomEffect::LaserSweep => {
            "Each controller holds a laser line of its own. A trigger sends two sheets across."
        }
        RoomEffect::Frost => {
            "Each controller keeps a patch of wall warm. A trigger freezes the room."
        }
        RoomEffect::WindowLight => {
            "Dust glitters round each controller. A trigger sends somebody past the window."
        }
        RoomEffect::Lanterns => {
            "Lanterns lean toward the controllers near them. A trigger brings a gust of wind."
        }
        RoomEffect::Peekaboo => {
            "They watch the controllers and duck from one held close. A trigger brings them all out."
        }
        RoomEffect::Cobwebs => {
            "Each controller lights the webs near it and scares the spiders. A trigger drops one."
        }
        RoomEffect::BlackHole => {
            "Each controller has a black hole of its own, up to four. Its trigger makes it swell."
        }
        RoomEffect::Thunderstorm => {
            "Lightning strikes the controllers in turn. A trigger calls it down."
        }
        _ => return None,
    })
}

/// What `effect` says before anyone turns it on in front of people who react to flashing light.
pub(super) fn flashing(effect: RoomEffect) -> Option<&'static str> {
    (effect == RoomEffect::Thunderstorm).then_some(
        "Flashing light: the whole wall flashes, never more than twice in a second. \
         Do not use it with anyone who is sensitive to flashing light.",
    )
}

/// What a wonder with no scan says: what to expect until there is one.
pub(super) fn no_scan(effect: RoomEffect, projector: &str) -> Option<String> {
    controllers(effect)?;
    Some(format!(
        "{projector} has no scan yet, so this cannot follow the room."
    ))
}

/// What `scan` lacks that `effect` would draw on, and what it does instead.
pub(super) fn missing(effect: RoomEffect, scan: &ScanData) -> Option<&'static str> {
    controllers(effect)?;
    let has = |kinds: &[FeatureKind]| scan.features.iter().any(|f| kinds.contains(&f.kind));
    let shelf = has(&[FeatureKind::Ledge, FeatureKind::Lip]);
    let flat = scan.relief.is_none();
    match effect {
        RoomEffect::Lanterns if !shelf => Some(
            "The scan found no shelf, so the lanterns hang from the highest edge. \
             A new scan may find one.",
        ),
        RoomEffect::Cobwebs if !shelf && !has(&[FeatureKind::Corner]) => {
            Some("The scan found no corner or shelf to spin a web in. A new scan may find one.")
        }
        RoomEffect::Peekaboo if !shelf && !has(&[FeatureKind::Upright]) => Some(
            "The scan found few places to hide, so few creatures will show. A new scan may help.",
        ),
        RoomEffect::WindowLight if flat => {
            Some("This scan has no depth, so only the shelves throw a shadow.")
        }
        RoomEffect::LaserSweep if flat => {
            Some("This scan has no depth, so the line only bends at the shelves.")
        }
        RoomEffect::Thunderstorm if flat => {
            Some("This scan has no depth, so the lightning goes by the edges and shelves.")
        }
        _ if scan.edges.data.iter().all(|v| *v == 0) => {
            Some("The scan found no edges here, so there is little to draw on. Try a new scan.")
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wonder_says_what_controllers_do_and_what_a_bare_scan_lacks() {
        let mut bare = crate::editor::scan::leaning_scan("left");
        bare.features.clear();
        bare.relief = None;
        bare.edges.data.fill(0);
        for e in &RoomEffect::ALL[15..25] {
            assert!(controllers(*e).is_some_and(|w| w.ends_with('.')), "{e:?}");
            assert!(missing(*e, &bare).is_some(), "{e:?}");
            assert!(no_scan(*e, "left").is_some_and(|w| w.starts_with("left")));
        }
        // Only the storm flashes the whole wall, and it says so.
        let warned = RoomEffect::ALL.iter().filter(|e| flashing(**e).is_some());
        assert_eq!(warned.count(), 1);
        assert!(flashing(RoomEffect::Thunderstorm).is_some());
        // The effects before them keep the words they have.
        assert!(controllers(RoomEffect::Kintsugi).is_none());
        assert!(missing(RoomEffect::Snow, &bare).is_none());
        // With an edge, the tide has something to climb.
        bare.edges.data[0] = 255;
        assert!(missing(RoomEffect::Tide, &bare).is_none());
    }
}
