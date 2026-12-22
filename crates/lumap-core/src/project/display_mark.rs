//! What a show remembers of the display a projector is on, beyond the name the system gives it
//! today: a mark of the monitor itself, so that a projector is known again after a restart or on
//! another socket.
//!
//! The system's own words for a monitor name its model and its connection and may hold a serial
//! number. They never get this far: a [`DisplayIdentity`] is made of two short digests, and even
//! those are left out of whatever prints a show for people or for a log.

use super::output::Output;
use serde::{Deserialize, Serialize};
use std::fmt;

/// How many hexadecimal digits each half of a [`DisplayIdentity`] has.
const HALF: usize = 16;

/// Which monitor a display is: a digest of its model and a digest of the monitor on its
/// connection, `<model>-<connection>`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DisplayIdentity(String);

impl DisplayIdentity {
    /// An identity from its two digests; `None` unless each is sixteen hexadecimal digits, so a
    /// monitor's own words can never be kept by mistake.
    #[must_use]
    pub fn new(model: &str, connection: &str) -> Option<Self> {
        let digest = |s: &str| s.len() == HALF && s.bytes().all(|b| b.is_ascii_hexdigit());
        (digest(model) && digest(connection)).then(|| {
            Self(format!(
                "{}-{}",
                model.to_ascii_lowercase(),
                connection.to_ascii_lowercase()
            ))
        })
    }

    /// True when `other` is a monitor of the same model, on this connection or another.
    #[must_use]
    pub fn same_model(&self, other: &Self) -> bool {
        let model = |s: &Self| s.0.split_once('-').map(|(model, _)| model.to_string());
        model(self).is_some_and(|m| model(other) == Some(m))
    }
}

impl fmt::Debug for DisplayIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DisplayIdentity(not shown)")
    }
}

/// Where a projector's display stands now. Worked out while lumap runs, never written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Standing {
    /// The placement says where it is.
    #[default]
    Placed,
    /// The displays have just changed, and which is which is being read.
    Looking,
    /// As `Looking`, during a show, and its picture is on none of them: the display in its place
    /// may be another one, so none counts until it is known.
    Unsure,
    /// None of the displays is this projector's, whatever the placement's name says.
    Away,
}

/// What a show remembers of the display one projector is on.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DisplayMark {
    /// The placement's display name this belongs to: a projector put on another display by hand
    /// leaves its old mark behind.
    #[serde(default)]
    pub called: String,
    /// Which monitor it is, once the system has said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<DisplayIdentity>,
    /// The display's width when the picture was made for it; 0 when not known.
    #[serde(default)]
    pub width: u32,
    /// The display's height when the picture was made for it; 0 when not known.
    #[serde(default)]
    pub height: u32,
    /// Where the display stands now.
    #[serde(skip)]
    pub standing: Standing,
}

/// For serde: a mark with no identity holds nothing worth writing.
#[allow(clippy::ref_option)] // serde hands `skip_serializing_if` a reference to the field.
pub(crate) fn nothing_to_keep(mark: &Option<DisplayMark>) -> bool {
    mark.as_ref().is_none_or(|m| m.identity.is_none())
}

impl Output {
    /// The mark of the display this projector is placed on; `None` when there is none, or when
    /// it belongs to a display the projector is no longer placed on.
    #[must_use]
    pub fn display_mark(&self) -> Option<&DisplayMark> {
        let named = |s: &str| s.trim_start_matches('\\').to_string();
        let placed = self.placement.as_ref()?;
        self.display
            .as_ref()
            .filter(|m| !placed.monitor.is_empty() && named(&m.called) == named(&placed.monitor))
    }
}

/// True when two sizes have the same shape, give or take the pixel a scaler rounds away.
#[must_use]
pub fn same_shape(a: (u32, u32), b: (u32, u32)) -> bool {
    let (p, q) = (
        u64::from(a.0) * u64::from(b.1),
        u64::from(b.0) * u64::from(a.1),
    );
    p.abs_diff(q) * 100 <= p.max(q)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{demo_project, Placement, Project};
    use super::*;

    const MODEL: &str = "00112233445566aa";

    fn identity(connection: &str) -> DisplayIdentity {
        DisplayIdentity::new(MODEL, connection).unwrap()
    }

    #[test]
    fn an_identity_takes_digests_only_and_never_prints_itself() {
        assert_eq!(DisplayIdentity::new("ACR0123", "5&1a2b&0&UID4352"), None);
        assert_eq!(DisplayIdentity::new(MODEL, "00112233445566zz"), None);
        let one = identity("1111111111111111");
        let other = identity("2222222222222222");
        assert!(one.same_model(&other) && one != other);
        let stranger = DisplayIdentity::new("ffffffffffffffff", "1111111111111111").unwrap();
        assert!(!one.same_model(&stranger));
        let printed = format!("{one:?}");
        assert!(!printed.contains(MODEL) && !printed.contains("1111"));
    }

    #[test]
    fn a_show_keeps_the_mark_and_one_without_it_reads_and_writes_as_before() {
        let plain = demo_project().to_toml().unwrap();
        assert!(!plain.contains("[outputs.display]"));
        let mut p = demo_project();
        p.outputs[0].placement = Some(Placement {
            monitor: r"\\.\DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        p.outputs[0].display = Some(DisplayMark {
            called: r"\\.\DISPLAY2".into(),
            standing: Standing::Away,
            ..DisplayMark::default()
        });
        // Only what is worked out while lumap runs: nothing for the file.
        assert!(!p.to_toml().unwrap().contains("[outputs.display]"));
        let mark = p.outputs[0].display.as_mut().unwrap();
        mark.identity = Some(identity("1111111111111111"));
        (mark.width, mark.height) = (1920, 1080);
        let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
        let kept = back.outputs[0].display_mark().unwrap();
        assert_eq!(kept.identity, Some(identity("1111111111111111")));
        assert_eq!((kept.width, kept.height), (1920, 1080));
        assert_eq!(kept.standing, Standing::Placed, "read afresh each time");
        assert!(!format!("{back:?}").contains(MODEL), "never in a log");
        assert!(Project::from_toml(&plain).unwrap().outputs[0]
            .display
            .is_none());
    }

    #[test]
    fn a_projector_put_on_another_display_leaves_its_mark_behind() {
        let mut p = demo_project();
        let o = &mut p.outputs[0];
        o.display = Some(DisplayMark {
            called: r"\.\DISPLAY2".into(),
            ..DisplayMark::default()
        });
        assert!(o.display_mark().is_none(), "placed nowhere");
        let mut on = |name: &str| {
            o.placement = Some(Placement {
                monitor: name.into(),
                x: 0,
                y: 0,
            });
            o.display_mark().is_some()
        };
        assert!(on(r"\\.\DISPLAY2"));
        assert!(!on(r"\\.\DISPLAY3"));
        assert!(!on(""));
    }

    #[test]
    fn a_smaller_picture_of_the_same_shape_still_fits() {
        assert!(same_shape((1920, 1080), (1280, 720)));
        assert!(same_shape((1366, 768), (1920, 1080)));
        assert!(!same_shape((1920, 1080), (1024, 768)));
        assert!(!same_shape((1920, 1080), (1920, 1200)));
    }
}
