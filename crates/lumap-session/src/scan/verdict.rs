//! Whether a finished scan is good enough, in one word and one sentence with the one thing to
//! change. The person on the results sheet and the assistant are told by the same limits, which
//! stand here and nowhere else.

use super::{RepeatReason, ScanData, SuspectPair};
use lumap_vision::framing::{self, Framing, Problem};

/// Less of the projector's picture seen than this is too little to put surfaces on. The
/// assistant's own limit since it first judged a scan; the person was not told of it.
const SEEN_LEAST: f64 = 0.15;
/// Less of the projector's picture seen than this leaves out more than is there. Half is chosen
/// for that reason alone; no scan was measured for it.
const SEEN_WELL: f64 = 0.5;
/// Less of the lit wall read than this is a scan to do again. The six drawn cameras of the scan
/// bench (2026-12-22) fall in two groups: 90 to 99 % for the ones that scan well, 13 and 30 %
/// for an upright phone and an action camera, whose scans were useless. This lies between them
/// (the numbers are in the notes of `todo/scan-bench.md`).
pub const READ_LEAST: f64 = 0.5;
/// Less of the lit wall read than this has holes a person will meet: a little under the worst
/// of the good group, a wall burnt white (90 %).
pub const READ_WELL: f64 = 0.85;
/// Projector light that adds less than this many of 255 levels to the camera's picture, on
/// average, is faint. The assistant's limit, as above.
pub const FAINT: f64 = 12.0;

/// How a finished scan came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Go on with it.
    Good,
    /// Go on with it, knowing what is weak.
    Usable,
    /// Change one thing and scan again.
    Again,
}

impl Verdict {
    /// The word a person is told.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Good => "Good",
            Self::Usable => "Usable",
            Self::Again => "Scan again",
        }
    }
}

/// The verdict on one projector's scan.
#[derive(Debug, Clone, PartialEq)]
pub struct Judged {
    /// The word.
    pub verdict: Verdict,
    /// Why, and the one thing to change.
    pub why: String,
    /// The share of the wall the projector lights that the camera read, 0 to 1. `None` when
    /// the photos do not show where the light is.
    pub read: Option<f64>,
}

/// What a projector's scan found out about itself while it ran. It is known until the scan's
/// results are put away; the scan on disk does not keep it.
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    /// The projector.
    pub projector: String,
    /// Why white and black at the end differed from white and black at the start, if they did.
    pub closing: Option<RepeatReason>,
    /// The stripe pairs that still did not add up after they were photographed again.
    pub suspects: Vec<SuspectPair>,
    /// So many pairs did not add up that the scan stopped checking itself.
    pub unchecked: bool,
    /// How exactly a typical part of the picture is placed: give or take this many projector
    /// pixels across, and down.
    pub placed: Option<(f64, f64)>,
}

impl Checked {
    /// What went on in the room during the scan, the worst first.
    fn disturbed(&self) -> Option<RepeatReason> {
        let all = || {
            self.closing
                .into_iter()
                .chain(self.suspects.iter().map(|s| s.reason))
        };
        all()
            .find(|r| *r == RepeatReason::CameraMoved)
            .or_else(|| all().next())
    }
}

/// Judges `scan`, by what it found out about itself while it ran when that is still known.
#[must_use]
pub fn judge(scan: &ScanData, checked: Option<&Checked>) -> Judged {
    let view = framing::check(&scan.white, &scan.black);
    let read = share_read(scan, &view);
    let (verdict, why) = say(scan, checked, &view, read);
    Judged { verdict, why, read }
}

/// The share of the camera pixels the projector lights that read.
fn share_read(scan: &ScanData, view: &Framing) -> Option<f64> {
    view.bounds?;
    let lit = &view.footprint;
    let (mut all, mut read) = (0usize, 0usize);
    for y in 0..lit.height {
        for x in 0..lit.width {
            if lit.get(x, y) > 0 {
                all += 1;
                read += usize::from(scan.corr.get(x, y).is_some());
            }
        }
    }
    (all > 0).then(|| read as f64 / all as f64)
}

fn say(
    scan: &ScanData,
    checked: Option<&Checked>,
    view: &Framing,
    read: Option<f64>,
) -> (Verdict, String) {
    let disturbed = checked.and_then(Checked::disturbed);
    if disturbed == Some(RepeatReason::CameraMoved) {
        let why = "The camera moved during the scan. Stand it on something firm.";
        return (Verdict::Again, why.into());
    }
    let seen = scan.coverage();
    if seen < SEEN_LEAST {
        let fix = change(view).unwrap_or("Darken the room or turn the projector up.");
        let why = format!(
            "Only {:.0}% of the projector's picture was read. {fix}",
            seen * 100.0
        );
        return (Verdict::Again, why);
    }
    if let Some(read) = read.filter(|r| *r < READ_LEAST) {
        let fix = change(view).unwrap_or(
            "The camera is too far or too soft to see the fine stripes. Move it closer, or turn \
             a phone on its side, so the light fills its picture.",
        );
        let why = format!("Only {:.0}% of the lit wall was read. {fix}", read * 100.0);
        return (Verdict::Again, why);
    }
    if let Some(weak) = weakness(scan, checked, disturbed, view, read, seen) {
        return (Verdict::Usable, weak);
    }
    let why = match read {
        Some(read) => format!("lumap read {:.0}% of the lit wall.", read * 100.0),
        None => format!(
            "lumap read {:.0}% of the projector's picture.",
            seen * 100.0
        ),
    };
    (Verdict::Good, why)
}

/// What is weak about a scan that can be used, the most telling first.
fn weakness(
    scan: &ScanData,
    checked: Option<&Checked>,
    disturbed: Option<RepeatReason>,
    view: &Framing,
    read: Option<f64>,
    seen: f64,
) -> Option<String> {
    let in_the_room = match disturbed {
        Some(RepeatReason::Daylight) => Some(
            "The room's light changed during the scan, so some places may sit a little off. Keep \
             lamps and curtains as they are while it runs.",
        ),
        Some(RepeatReason::MovedObject) => Some(
            "Something moved in the light during the scan, so surfaces there may sit a little \
             off. Stay out of the light while it runs.",
        ),
        Some(RepeatReason::Late) => Some(
            "Some of the camera's pictures came too late, so some places may sit a little off. \
             Close other programs that use the camera or the network.",
        ),
        Some(RepeatReason::CameraMoved) | None => None,
    };
    if let Some(why) = in_the_room {
        return Some(why.into());
    }
    if checked.is_some_and(|c| c.unchecked) {
        return Some(
            "The camera's pictures kept changing, so lumap could not check this scan. Look \
             whether the outlines sit on the real edges."
                .into(),
        );
    }
    if view
        .problems
        .iter()
        .any(|p| matches!(p, Problem::CutOff(_)))
    {
        return Some(
            "The light runs off the camera's view, so that part of the wall is missing. Move the \
             camera back or turn it towards the light."
                .into(),
        );
    }
    if let Some(read) = read.filter(|r| *r < READ_WELL) {
        let fix = change(view).unwrap_or("Move the camera closer to read more of it.");
        return Some(format!(
            "lumap read {:.0}% of the lit wall, so there are holes. {fix}",
            read * 100.0
        ));
    }
    if seen < SEEN_WELL {
        return Some(format!(
            "The camera saw {:.0}% of the projector's picture, and surfaces can only go there. \
             Turn the camera so that all of the light is in its view.",
            seen * 100.0
        ));
    }
    (scan.stats.mean_contrast < FAINT).then(|| {
        "The projector's light is faint in the camera's picture. Darken the room or turn the \
         projector up."
            .into()
    })
}

/// The one thing to change about how the camera sees the light: the light itself before where
/// the camera stands.
fn change(view: &Framing) -> Option<&'static str> {
    let has = |wanted: fn(&Problem) -> bool| view.problems.iter().any(wanted);
    if has(|p| matches!(p, Problem::Washed(_) | Problem::Overlit(_))) {
        Some("The room's own light washes the wall out: close the curtains or switch the lamp off.")
    } else if has(|p| matches!(p, Problem::Burnt(_))) {
        Some("The wall comes out pure white: turn the camera's exposure down.")
    } else if has(|p| matches!(p, Problem::Small(_) | Problem::Far(_) | Problem::Bars(_))) {
        Some(
            "The camera sees the light too small. Move it closer, or turn a phone on its side, so \
             the light fills its picture.",
        )
    } else if has(|p| matches!(p, Problem::Dim)) {
        Some("The projector's light is faint: darken the room or turn the projector up.")
    } else if has(|p| matches!(p, Problem::CutOff(_))) {
        Some(
            "The light runs off the camera's view: move the camera back or turn it towards the \
             light.",
        )
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::beam_wall;
    use lumap_vision::graycode::Axis;

    /// A wall whose light, 640 camera pixels wide from x = 40, reads up to the share `upto`.
    fn wall(upto: f64) -> ScanData {
        let folder = std::env::temp_dir().join("lumap-verdict-tests");
        let mut scan = beam_wall(folder, 0, None);
        scan.stats.mean_contrast = 120.0;
        let (width, last) = (scan.corr.cam_w as usize, 40.0 + 640.0 * upto);
        for (i, p) in scan.corr.proj.iter_mut().enumerate() {
            if (i % width) as f64 >= last {
                *p = [f32::NAN; 2];
            }
        }
        scan
    }

    fn checked(closing: Option<RepeatReason>) -> Checked {
        Checked {
            projector: "left".into(),
            closing,
            suspects: Vec::new(),
            unchecked: false,
            placed: None,
        }
    }

    #[test]
    fn a_wall_read_whole_is_good_and_one_read_in_part_is_not() {
        let good = judge(&wall(1.0), Some(&checked(None)));
        assert_eq!(good.verdict, Verdict::Good, "{good:?}");
        assert_eq!(good.why, "lumap read 100% of the lit wall.");

        let holes = judge(&wall(0.7), None);
        assert_eq!(holes.verdict, Verdict::Usable, "{holes:?}");
        assert!(holes.why.contains("70% of the lit wall"), "{holes:?}");

        let little = judge(&wall(0.3), None);
        assert_eq!(little.verdict, Verdict::Again, "{little:?}");
        assert!(little.why.starts_with("Only 30% of the lit wall"));
        assert!(little.why.contains("too far or too soft"), "{little:?}");
    }

    #[test]
    fn a_camera_that_moved_asks_for_another_scan_however_much_was_read() {
        let closing = judge(&wall(1.0), Some(&checked(Some(RepeatReason::CameraMoved))));
        assert_eq!(closing.verdict, Verdict::Again);
        assert!(closing.why.starts_with("The camera moved during the scan."));

        // A pair of stripes says it too, and outweighs what else went on.
        let mut both = checked(Some(RepeatReason::Daylight));
        both.suspects.push(SuspectPair {
            axis: Axis::X,
            bit: 4,
            reason: RepeatReason::CameraMoved,
            alarm_fraction: 0.1,
            peak_error: 0.4,
            repeats: 2,
        });
        assert_eq!(judge(&wall(1.0), Some(&both)), closing);
    }

    #[test]
    fn what_else_went_on_leaves_the_scan_usable_and_is_named() {
        for (reason, words) in [
            (RepeatReason::Daylight, "light changed"),
            (RepeatReason::MovedObject, "Something moved in the light"),
            (RepeatReason::Late, "came too late"),
        ] {
            let judged = judge(&wall(1.0), Some(&checked(Some(reason))));
            assert_eq!(judged.verdict, Verdict::Usable);
            assert!(judged.why.contains(words), "{judged:?}");
        }
        let mut gave_up = checked(None);
        gave_up.unchecked = true;
        let judged = judge(&wall(1.0), Some(&gave_up));
        assert_eq!(judged.verdict, Verdict::Usable);
        assert!(judged.why.contains("could not check"), "{judged:?}");
    }

    #[test]
    fn too_little_of_the_projectors_picture_is_a_scan_to_do_again() {
        let mut scan = wall(1.0);
        scan.stats.coverage = 0.06;
        let judged = judge(&scan, None);
        assert_eq!(judged.verdict, Verdict::Again);
        assert_eq!(
            judged.why,
            "Only 6% of the projector's picture was read. Darken the room or turn the projector up."
        );
        scan.stats.coverage = 0.4;
        assert_eq!(judge(&scan, None).verdict, Verdict::Usable);
    }

    #[test]
    fn faint_light_is_said() {
        let mut scan = wall(1.0);
        scan.stats.mean_contrast = 5.0;
        let judged = judge(&scan, None);
        assert_eq!(judged.verdict, Verdict::Usable);
        assert!(judged.why.contains("faint"), "{judged:?}");
    }
}
