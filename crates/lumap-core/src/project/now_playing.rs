//! The Now Playing panel's settings: style, album art, visualizer, volume bar, track progress,
//! colour override, and brightness cap. Every field defaults, so `{"kind": "now_playing"}` is
//! complete without a schema bump.

use super::device::{from_hex, hex};
use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// Visual style of a Now Playing panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NowPlayingStyle {
    /// Luxury champagne-gold & cyan glass card tailored for dark walls.
    #[default]
    Atelier,
    /// Monochrome high-contrast typography and crisp bars.
    Minimal,
    /// Luminous electric cyan and magenta tube glow.
    Neon,
    /// Amber segmented LCD bars and retro display chrome.
    Retro,
}

impl NowPlayingStyle {
    /// Every style, in menu order.
    pub const ALL: [Self; 4] = [Self::Atelier, Self::Minimal, Self::Neon, Self::Retro];

    /// Menu label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Atelier => "Atelier",
            Self::Minimal => "Minimal",
            Self::Neon => "Neon",
            Self::Retro => "Retro",
        }
    }

    /// Name used in project files and parameter addresses.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Atelier => "atelier",
            Self::Minimal => "minimal",
            Self::Neon => "neon",
            Self::Retro => "retro",
        }
    }

    /// The style with this name (project name or label), ignoring case.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL
            .into_iter()
            .find(|s| s.name().eq_ignore_ascii_case(name) || s.label().eq_ignore_ascii_case(name))
    }
}

/// Default maximum brightness so the panel never floods a dark wall.
pub const NOW_PLAYING_PEAK: f32 = 0.75;
/// Fallback aspect ratio (width / height) until measured from a quad surface.
pub const NOW_PLAYING_WIDE: f32 = 1.25;
/// Allowed width-over-height aspect range for layout.
pub const NOW_PLAYING_WIDE_RANGE: (f32, f32) = (0.4, 4.0);

/// Settings for a live Now Playing + audio spectrum + speaker volume panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)] // each toggle is a separate TOML & OSC switch
pub struct NowPlaying {
    /// Visual style.
    #[serde(default)]
    pub style: NowPlayingStyle,
    /// Show album art thumbnail when provided by the active media session.
    #[serde(default = "yes")]
    pub show_art: bool,
    /// Show the animated spectrum visualizer.
    #[serde(default = "yes")]
    pub show_visualizer: bool,
    /// Show the system master volume bar and mute badge.
    #[serde(default = "yes")]
    pub show_volume: bool,
    /// Show the track timeline progress bar and elapsed/total time.
    #[serde(default = "yes")]
    pub show_progress: bool,
    /// Accent colour override, RGBA in `[0,1]`; `None` uses the style's palette.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[f32; 4]>,
    /// Maximum brightness cap in `0..=1`.
    #[serde(default = "default_peak")]
    pub peak: f32,
    /// Measured surface aspect ratio (`0` until fitted to a quad).
    #[serde(default)]
    pub wide: f32,
}

fn yes() -> bool {
    true
}

fn default_peak() -> f32 {
    NOW_PLAYING_PEAK
}

impl Default for NowPlaying {
    fn default() -> Self {
        Self {
            style: NowPlayingStyle::default(),
            show_art: true,
            show_visualizer: true,
            show_volume: true,
            show_progress: true,
            color: None,
            peak: NOW_PLAYING_PEAK,
            wide: 0.0,
        }
    }
}

impl NowPlaying {
    /// Measured aspect ratio clamped to [`NOW_PLAYING_WIDE_RANGE`], or [`NOW_PLAYING_WIDE`].
    #[must_use]
    pub fn shape(&self) -> f32 {
        if self.wide.is_finite() && self.wide > 0.0 {
            self.wide
                .clamp(NOW_PLAYING_WIDE_RANGE.0, NOW_PLAYING_WIDE_RANGE.1)
        } else {
            NOW_PLAYING_WIDE
        }
    }

    /// Reads `/source/<id>/<rest>`.
    #[must_use]
    pub fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        use ParamValue::{Bool, Number, Text};
        Some(match rest {
            ["style"] => Text(self.style.name().into()),
            ["show_art"] => Bool(self.show_art),
            ["show_visualizer"] => Bool(self.show_visualizer),
            ["show_volume"] => Bool(self.show_volume),
            ["show_progress"] => Bool(self.show_progress),
            ["color"] => Text(self.color.map_or_else(|| "auto".into(), hex)),
            ["peak"] => Number(f64::from(self.peak)),
            ["wide"] => Number(f64::from(self.wide)),
            _ => return None,
        })
    }

    /// Patches `/source/<id>/<rest>`; returns `None` for unknown fields and `Some(false)` for bad values.
    pub fn apply(&mut self, rest: &[&str], value: &ParamValue) -> Option<bool> {
        let flag = |at: &mut bool| value.as_bool().map(|v| *at = v).is_some();
        let number = value.as_f64().filter(|v| v.is_finite());
        Some(match rest {
            ["style"] => {
                let by_number = number
                    .filter(|n| n.fract() == 0.0 && *n >= 0.0)
                    .and_then(|n| NowPlayingStyle::ALL.get(n as usize).copied());
                let chosen = match value {
                    ParamValue::Text(t) => NowPlayingStyle::named(t).or(by_number),
                    _ => by_number,
                };
                chosen.map(|s| self.style = s).is_some()
            }
            ["show_art"] => flag(&mut self.show_art),
            ["show_visualizer"] => flag(&mut self.show_visualizer),
            ["show_volume"] => flag(&mut self.show_volume),
            ["show_progress"] => flag(&mut self.show_progress),
            ["color"] => match value {
                ParamValue::Text(t) if t.trim().eq_ignore_ascii_case("auto") || t.is_empty() => {
                    self.color = None;
                    true
                }
                ParamValue::Text(t) => from_hex(t).map(|c| self.color = Some(c)).is_some(),
                _ => false,
            },
            ["peak"] => number
                .map(|n| self.peak = n.clamp(0.0, 1.0) as f32)
                .is_some(),
            ["wide"] => number
                .map(|n| {
                    self.wide = if n <= 0.0 {
                        0.0
                    } else {
                        (n as f32).clamp(NOW_PLAYING_WIDE_RANGE.0, NOW_PLAYING_WIDE_RANGE.1)
                    };
                })
                .is_some(),
            _ => return None,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::params::{ParamAddress, ParamPatch};
    use crate::project::{Project, Source, SourceKind};

    #[test]
    fn bare_toml_defaults_and_live_addresses_round_trip() {
        let src: Source = toml::from_str("id = \"np\"\nkind = \"now_playing\"\n").unwrap();
        let SourceKind::NowPlaying(np) = &src.kind else {
            panic!("expected NowPlaying")
        };
        assert_eq!(np, &NowPlaying::default());
        assert_eq!(np.shape(), NOW_PLAYING_WIDE);

        let mut project = Project::default();
        project.sources.push(src);

        let set = |p: &mut Project, k: &str, value: ParamValue| {
            let address = ParamAddress::parse(&format!("/source/np/{k}")).unwrap();
            p.apply_patch(&ParamPatch { address, value })
        };
        let get = |p: &Project, k: &str| {
            let address = ParamAddress::parse(&format!("/source/np/{k}")).unwrap();
            p.get_param(&address)
        };

        set(&mut project, "style", ParamValue::Text("neon".into())).unwrap();
        assert_eq!(
            get(&project, "style"),
            Some(ParamValue::Text("neon".into()))
        );
        set(&mut project, "style", ParamValue::Number(3.0)).unwrap();
        assert_eq!(
            get(&project, "style"),
            Some(ParamValue::Text("retro".into()))
        );
        assert!(set(&mut project, "style", ParamValue::Text("bogus".into())).is_err());

        for key in [
            "show_art",
            "show_visualizer",
            "show_volume",
            "show_progress",
        ] {
            set(&mut project, key, ParamValue::Bool(false)).unwrap();
            assert_eq!(get(&project, key), Some(ParamValue::Bool(false)));
        }

        set(&mut project, "color", ParamValue::Text("#ffaa22".into())).unwrap();
        assert_eq!(
            get(&project, "color"),
            Some(ParamValue::Text("#ffaa22".into()))
        );
        set(&mut project, "color", ParamValue::Text("auto".into())).unwrap();
        assert_eq!(
            get(&project, "color"),
            Some(ParamValue::Text("auto".into()))
        );
        assert!(set(&mut project, "color", ParamValue::Text("nope".into())).is_err());
        assert!(set(&mut project, "color", ParamValue::Bool(true)).is_err());

        set(&mut project, "peak", ParamValue::Number(0.45)).unwrap();
        assert_eq!(
            get(&project, "peak"),
            Some(ParamValue::Number(f64::from(0.45_f32)))
        );
        set(&mut project, "wide", ParamValue::Number(8.0)).unwrap();
        assert_eq!(
            get(&project, "wide"),
            Some(ParamValue::Number(f64::from(NOW_PLAYING_WIDE_RANGE.1)))
        );
        set(&mut project, "wide", ParamValue::Number(0.0)).unwrap();
        let SourceKind::NowPlaying(np_end) = &project.sources[0].kind else {
            panic!()
        };
        assert_eq!(np_end.shape(), NOW_PLAYING_WIDE);
        assert!(get(&project, "unknown").is_none());
        assert!(set(&mut project, "unknown", ParamValue::Bool(true)).is_err());

        let reparsed: Source =
            toml::from_str(&toml::to_string(&project.sources[0]).unwrap()).unwrap();
        assert_eq!(reparsed, project.sources[0]);
    }
}
