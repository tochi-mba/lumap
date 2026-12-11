//! The device status panel's settings: which of the laptop's battery, its Wi-Fi and the
//! phone's battery it shows, in which style, and how bright it may get. Every field has a
//! default, so `{"kind": "device_status"}` is a whole panel and no schema bump was needed.

use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// How the panel's icons are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusStyle {
    /// A glass orb of liquid for the laptop, a beacon whose rings follow the signal, and a
    /// little phone filling up.
    #[default]
    Orb,
    /// Clean line icons inside a thick ring gauge.
    Minimal,
    /// Glowing tube outlines that flicker when something changes.
    Neon,
    /// Pixel-art segmented bars and LCD digits.
    Retro,
}

impl StatusStyle {
    /// Every style, in menu order.
    pub const ALL: [Self; 4] = [Self::Orb, Self::Minimal, Self::Neon, Self::Retro];

    /// The name shown in menus.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Orb => "Orb",
            Self::Minimal => "Minimal",
            Self::Neon => "Neon",
            Self::Retro => "Retro",
        }
    }

    /// The name used in project files and parameter values.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Orb => "orb",
            Self::Minimal => "minimal",
            Self::Neon => "neon",
            Self::Retro => "retro",
        }
    }

    /// The style with this name (as in a file, or its menu label), any case.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL
            .into_iter()
            .find(|s| s.name().eq_ignore_ascii_case(name) || s.label().eq_ignore_ascii_case(name))
    }
}

/// How the shown items are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusLayout {
    /// Side by side on a wide place, one above the other on a tall one.
    #[default]
    Auto,
    /// Side by side.
    Row,
    /// One above the other.
    Stack,
}

impl StatusLayout {
    /// Every layout, in menu order.
    pub const ALL: [Self; 3] = [Self::Auto, Self::Row, Self::Stack];

    /// The name shown in menus.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "By shape",
            Self::Row => "In a row",
            Self::Stack => "In a stack",
        }
    }

    /// The name used in project files and parameter values.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Row => "row",
            Self::Stack => "stack",
        }
    }

    /// Whether the items go side by side on a place `wide` times as wide as tall.
    #[must_use]
    pub fn is_row(self, wide: f32) -> bool {
        match self {
            Self::Auto => wide >= ROW_FROM,
            Self::Row => true,
            Self::Stack => false,
        }
    }
}

/// The shape from which `auto` lays the items side by side: a little wider than square.
pub const ROW_FROM: f32 = 1.25;
/// The shape a panel is drawn at until its place has been measured.
pub const STATUS_WIDE: f32 = 1.6;
/// The brightest a panel gets when nothing says otherwise.
pub const STATUS_PEAK: f32 = 0.75;
/// The narrowest and widest shapes a panel is drawn at.
pub const STATUS_WIDE_RANGE: (f32, f32) = (0.25, 6.0);

/// A device status panel: the laptop's battery, its Wi-Fi and the phone's battery.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)] // each switch is its own setting in the file
pub struct DeviceStatus {
    /// How the icons are drawn.
    #[serde(default)]
    pub style: StatusStyle,
    /// Show the laptop's battery.
    #[serde(default = "yes")]
    pub show_laptop: bool,
    /// Show the Wi-Fi.
    #[serde(default = "yes")]
    pub show_wifi: bool,
    /// Show the phone's battery (through Phone Link on Windows).
    #[serde(default = "yes")]
    pub show_phone: bool,
    /// Write what each item is under it.
    #[serde(default = "yes")]
    pub show_labels: bool,
    /// Write the Wi-Fi network's name on the wall. Off by default: the name is the
    /// household's own.
    #[serde(default)]
    pub show_ssid: bool,
    /// A colour in place of the style's own main colour, RGBA in `[0,1]`. Low and critical
    /// keep their amber and red, so a warning still reads as one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[f32; 4]>,
    /// The brightest any of it gets, 0 to 1 (it is projected: a bright patch glares).
    #[serde(default = "default_peak")]
    pub peak: f32,
    /// Side by side, one above the other, or by the place's shape.
    #[serde(default)]
    pub layout: StatusLayout,
    /// How many times as wide as tall the place is, so the icons keep their own shape; `0`
    /// until it is measured (putting the panel on a surface measures it).
    #[serde(default)]
    pub wide: f32,
}

fn yes() -> bool {
    true
}

fn default_peak() -> f32 {
    STATUS_PEAK
}

impl Default for DeviceStatus {
    fn default() -> Self {
        Self {
            style: StatusStyle::default(),
            show_laptop: true,
            show_wifi: true,
            show_phone: true,
            show_labels: true,
            show_ssid: false,
            color: None,
            peak: STATUS_PEAK,
            layout: StatusLayout::default(),
            wide: 0.0,
        }
    }
}

/// `#rrggbb` for a colour, as the `color` address reads and takes it.
pub(super) fn hex(c: [f32; 4]) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

/// A colour from `#rrggbb` (the `#` may be left out).
pub(super) fn from_hex(text: &str) -> Option<[f32; 4]> {
    let t = text.trim().trim_start_matches('#');
    if t.len() != 6 || !t.is_ascii() {
        return None;
    }
    let part = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).ok();
    Some([
        f32::from(part(0)?) / 255.0,
        f32::from(part(2)?) / 255.0,
        f32::from(part(4)?) / 255.0,
        1.0,
    ])
}

impl DeviceStatus {
    /// The shape it is drawn at: the measured one, else [`STATUS_WIDE`].
    #[must_use]
    pub fn shape(&self) -> f32 {
        if self.wide.is_finite() && self.wide > 0.0 {
            self.wide.clamp(STATUS_WIDE_RANGE.0, STATUS_WIDE_RANGE.1)
        } else {
            STATUS_WIDE
        }
    }

    /// The value at `/source/<id>/<rest>`, for the addresses a panel has.
    #[must_use]
    pub fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        use ParamValue::{Bool, Number, Text};
        Some(match rest {
            ["style"] => Text(self.style.name().into()),
            ["layout"] => Text(self.layout.name().into()),
            ["show_laptop"] => Bool(self.show_laptop),
            ["show_wifi"] => Bool(self.show_wifi),
            ["show_phone"] => Bool(self.show_phone),
            ["show_labels"] => Bool(self.show_labels),
            ["show_ssid"] => Bool(self.show_ssid),
            ["color"] => Text(self.color.map_or_else(|| "auto".into(), hex)),
            ["peak"] => Number(f64::from(self.peak)),
            ["wide"] => Number(f64::from(self.wide)),
            _ => return None,
        })
    }

    /// Sets the value at `/source/<id>/<rest>`: `None` for an address a panel does not have,
    /// `Some(false)` for a value it cannot take. A style is its name (`neon`) or its number in
    /// [`StatusStyle::ALL`]; a colour is `#rrggbb`, or `auto` for the style's own.
    pub fn apply(&mut self, rest: &[&str], value: &ParamValue) -> Option<bool> {
        let flag = |at: &mut bool| value.as_bool().map(|v| *at = v).is_some();
        let number = value.as_f64().filter(|v| v.is_finite());
        Some(match rest {
            ["style"] => {
                let by_number = number
                    .filter(|n| n.fract() == 0.0 && *n >= 0.0)
                    .and_then(|n| StatusStyle::ALL.get(n as usize).copied());
                let chosen = match value {
                    ParamValue::Text(t) => StatusStyle::named(t).or(by_number),
                    _ => by_number,
                };
                chosen.map(|s| self.style = s).is_some()
            }
            ["layout"] => {
                let ParamValue::Text(t) = value else {
                    return Some(false);
                };
                StatusLayout::ALL
                    .into_iter()
                    .find(|l| l.name().eq_ignore_ascii_case(t.trim()))
                    .map(|l| self.layout = l)
                    .is_some()
            }
            ["show_laptop"] => flag(&mut self.show_laptop),
            ["show_wifi"] => flag(&mut self.show_wifi),
            ["show_phone"] => flag(&mut self.show_phone),
            ["show_labels"] => flag(&mut self.show_labels),
            ["show_ssid"] => flag(&mut self.show_ssid),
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
                        (n as f32).clamp(STATUS_WIDE_RANGE.0, STATUS_WIDE_RANGE.1)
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

    #[test]
    fn a_panel_reads_from_a_bare_kind_and_its_addresses_work_through_the_project() {
        use crate::params::{ParamAddress, ParamPatch};
        use crate::project::{Project, Source, SourceKind};
        let source: Source =
            toml::from_str("id = \"status\"\nkind = \"device_status\"\nstyle = \"neon\"\n")
                .unwrap();
        let SourceKind::DeviceStatus(d) = &source.kind else {
            panic!("a device status panel")
        };
        assert_eq!(
            d,
            &DeviceStatus {
                style: StatusStyle::Neon,
                ..DeviceStatus::default()
            }
        );
        assert_eq!(source.kind.label(), "device-status");
        // Written back and read again, it is the same panel.
        let text = toml::to_string(&source).unwrap();
        assert!(!text.contains("color"), "no colour of its own is left out");
        assert_eq!(toml::from_str::<Source>(&text).unwrap(), source);

        let mut p = Project::default();
        p.sources.push(source);
        let at = |rest: &str| ParamAddress::parse(&format!("/source/status/{rest}")).unwrap();
        let set = |p: &mut Project, rest: &str, value: ParamValue| {
            p.apply_patch(&ParamPatch {
                address: at(rest),
                value,
            })
        };
        set(&mut p, "style", ParamValue::Text("retro".into())).unwrap();
        assert_eq!(
            p.get_param(&at("style")),
            Some(ParamValue::Text("retro".into()))
        );
        set(&mut p, "show_phone", ParamValue::Bool(false)).unwrap();
        assert_eq!(
            p.get_param(&at("show_phone")),
            Some(ParamValue::Bool(false))
        );
        set(&mut p, "peak", ParamValue::Number(0.4)).unwrap();
        assert_eq!(
            p.get_param(&at("peak")),
            Some(ParamValue::Number(f64::from(0.4_f32)))
        );
        assert!(set(&mut p, "style", ParamValue::Text("plaid".into())).is_err());
        assert!(set(&mut p, "speed", ParamValue::Number(1.0)).is_err());
        assert_eq!(p.get_param(&at("speed")), None);
        assert!(p.validate().iter().all(|i| !i.error));
    }

    #[test]
    fn styles_have_distinct_names_and_are_found_by_either() {
        let names: std::collections::HashSet<_> =
            StatusStyle::ALL.iter().map(|s| s.name()).collect();
        assert_eq!(names.len(), StatusStyle::ALL.len());
        for s in StatusStyle::ALL {
            assert_eq!(StatusStyle::named(s.name()), Some(s));
            assert_eq!(StatusStyle::named(&s.label().to_uppercase()), Some(s));
        }
        assert_eq!(StatusStyle::named("plaid"), None);
    }

    #[test]
    fn layouts_follow_the_shape_only_when_asked_to() {
        assert!(StatusLayout::Auto.is_row(2.0));
        assert!(!StatusLayout::Auto.is_row(0.8));
        assert!(StatusLayout::Row.is_row(0.5));
        assert!(!StatusLayout::Stack.is_row(3.0));
    }

    #[test]
    fn every_address_round_trips_and_odd_values_are_refused() {
        let mut d = DeviceStatus::default();
        assert_eq!(d.shape(), STATUS_WIDE);
        let set = |d: &mut DeviceStatus, at: &str, v: ParamValue| {
            let rest: Vec<&str> = at.split('/').collect();
            d.apply(&rest, &v)
        };
        let get = |d: &DeviceStatus, at: &str| {
            let rest: Vec<&str> = at.split('/').collect();
            d.param(&rest)
        };
        assert_eq!(
            set(&mut d, "style", ParamValue::Text("neon".into())),
            Some(true)
        );
        assert_eq!(get(&d, "style"), Some(ParamValue::Text("neon".into())));
        assert_eq!(set(&mut d, "style", ParamValue::Number(3.0)), Some(true));
        assert_eq!(d.style, StatusStyle::Retro);
        assert_eq!(set(&mut d, "style", ParamValue::Number(9.0)), Some(false));
        assert_eq!(
            set(&mut d, "style", ParamValue::Text("x".into())),
            Some(false)
        );
        assert_eq!(
            set(&mut d, "layout", ParamValue::Text("stack".into())),
            Some(true)
        );
        assert_eq!(get(&d, "layout"), Some(ParamValue::Text("stack".into())));
        for flag in [
            "show_laptop",
            "show_wifi",
            "show_phone",
            "show_labels",
            "show_ssid",
        ] {
            let was = get(&d, flag).unwrap().as_bool().unwrap();
            assert_eq!(set(&mut d, flag, ParamValue::Bool(!was)), Some(true));
            assert_eq!(get(&d, flag), Some(ParamValue::Bool(!was)));
        }
        assert!(d.show_ssid);
        assert_eq!(get(&d, "color"), Some(ParamValue::Text("auto".into())));
        assert_eq!(
            set(&mut d, "color", ParamValue::Text("#ff8000".into())),
            Some(true)
        );
        assert_eq!(get(&d, "color"), Some(ParamValue::Text("#ff8000".into())));
        assert_eq!(
            set(&mut d, "color", ParamValue::Text("#ff80".into())),
            Some(false)
        );
        assert_eq!(set(&mut d, "color", ParamValue::Number(1.0)), Some(false));
        assert_eq!(
            set(&mut d, "color", ParamValue::Text("auto".into())),
            Some(true)
        );
        assert_eq!(d.color, None);
        assert_eq!(set(&mut d, "peak", ParamValue::Number(4.0)), Some(true));
        assert_eq!(get(&d, "peak"), Some(ParamValue::Number(1.0)));
        assert_eq!(
            set(&mut d, "peak", ParamValue::Number(f64::NAN)),
            Some(false)
        );
        assert_eq!(set(&mut d, "wide", ParamValue::Number(40.0)), Some(true));
        assert_eq!(d.shape(), STATUS_WIDE_RANGE.1);
        assert_eq!(set(&mut d, "wide", ParamValue::Number(-1.0)), Some(true));
        assert_eq!(d.wide, 0.0);
        assert_eq!(set(&mut d, "speed", ParamValue::Number(1.0)), None);
        assert_eq!(get(&d, "speed"), None);
    }
}
