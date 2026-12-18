//! One Controller Lamp choice over the two stored lamp fields.
//!
//! The project keeps two enums for the controller lamp: [`LampMode`] (who owns the light) and
//! [`AmbientLampMode`] (what it glows while the room is in ambient). Every wire (OSC
//! `/lightbar/mode`, the phone remote, the lab `lamp` action, automations) still speaks those
//! two, so old shows load unchanged. The editor shows one four-tile **Controller Lamp** card
//! instead, and [`LampChoice`] is the round trip between that card and the stored pair:
//! [`LampChoice::from_config`] reads it, [`LampChoice::apply`] writes it.

use super::{AmbientLampMode, LampMode, LightbarConfig};
use serde::Deserialize;
use std::sync::OnceLock;

const TERMS_JSON: &str = include_str!("../../../../docs/terms.json");

#[derive(Deserialize)]
struct TermEntry {
    name: String,
    #[serde(default)]
    also: Vec<String>,
    says: String,
}

static TILE_HELP: OnceLock<[String; 4]> = OnceLock::new();

fn tile_help_table() -> &'static [String; 4] {
    TILE_HELP.get_or_init(|| {
        let entries: Vec<TermEntry> = serde_json::from_str(TERMS_JSON).unwrap_or_default();
        let find = |label: &str| -> String {
            entries
                .iter()
                .find(|t| t.name.eq_ignore_ascii_case(label))
                .or_else(|| {
                    entries
                        .iter()
                        .find(|t| t.also.iter().any(|a| a.eq_ignore_ascii_case(label)))
                })
                .map(|t| t.says.clone())
                .unwrap_or_default()
        };
        [
            find(LampTile::FollowShow.label()),
            find(LampTile::AmbientGlow.label()),
            find(LampTile::LightBridge.label()),
            find(LampTile::Off.label()),
        ]
    })
}

/// The four tiles of the Controller Lamp card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LampTile {
    /// The lamp takes the show's colour (cues, `/lightbar/*`, the shade chips).
    FollowShow,
    /// The lamp glows a calm shade while the room is in ambient.
    AmbientGlow,
    /// Light travels between the wall and the controller while the room is in ambient.
    LightBridge,
    /// The lamp stays dark.
    Off,
}

impl LampTile {
    /// All tiles in card order.
    pub const ALL: [Self; 4] = [
        Self::FollowShow,
        Self::AmbientGlow,
        Self::LightBridge,
        Self::Off,
    ];

    /// The words on the tile (also its accessible name).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::FollowShow => "Follow Show",
            Self::AmbientGlow => "Ambient Glow",
            Self::LightBridge => "Light Bridge",
            Self::Off => "Lamp off",
        }
    }

    /// One sentence under the tile from `docs/terms.json`: what the lamp does when it is chosen.
    #[must_use]
    pub fn help(self) -> &'static str {
        let table = tile_help_table();
        let idx = match self {
            Self::FollowShow => 0,
            Self::AmbientGlow => 1,
            Self::LightBridge => 2,
            Self::Off => 3,
        };
        &table[idx]
    }
}

/// What the Ambient Glow tile glows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GlowKind {
    /// One fixed shade (`LightbarConfig::ambient_rgb`).
    #[default]
    Fixed,
    /// A colour that walks through the day, anchored to today's sunrise and sunset when the
    /// ambient schedule follows the real sun (see [`super::solar_lamp_hour`]).
    SolarSun,
}

impl GlowKind {
    /// Both kinds in card order.
    pub const ALL: [Self; 2] = [Self::Fixed, Self::SolarSun];

    /// The words on the sub-toggle.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fixed => "Fixed shade",
            Self::SolarSun => "Solar Sun",
        }
    }
}

/// The Controller Lamp card's whole state, mapped onto [`LightbarConfig`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LampChoice {
    /// The chosen tile.
    pub tile: LampTile,
    /// Ambient Glow's sub-choice (kept when another tile is chosen, so it comes back).
    pub glow: GlowKind,
    /// Follow Show only: hold the shade chips' colour and never blend to ambient (stored as
    /// [`LampMode::Manual`]).
    pub hold_shade: bool,
    /// Ambient Glow and Light Bridge only: keep glowing through shows too, instead of handing
    /// the lamp to show cues (stored as [`LampMode::Ambient`]).
    pub through_shows: bool,
}

impl LampChoice {
    /// Reads the card's state from the stored lamp fields.
    #[must_use]
    pub fn from_config(cfg: &LightbarConfig) -> Self {
        let glow = if cfg.ambient_lamp == AmbientLampMode::DayCycle {
            GlowKind::SolarSun
        } else {
            GlowKind::Fixed
        };
        let through_shows = cfg.lamp_mode == LampMode::Ambient;
        let tile = match (cfg.lamp_mode, cfg.ambient_lamp) {
            (LampMode::Off, _) => LampTile::Off,
            (LampMode::Manual, _)
            | (LampMode::FollowShow | LampMode::Ambient, AmbientLampMode::Off) => {
                LampTile::FollowShow
            }
            (_, AmbientLampMode::Fixed | AmbientLampMode::DayCycle) => LampTile::AmbientGlow,
            (_, AmbientLampMode::LightBridge) => LampTile::LightBridge,
        };
        // "Ambient, but no ambient shade" glows the show shade all the time: that is holding it.
        let hold_shade = cfg.lamp_mode == LampMode::Manual
            || (cfg.lamp_mode == LampMode::Ambient && cfg.ambient_lamp == AmbientLampMode::Off);
        Self {
            tile,
            glow,
            hold_shade: tile == LampTile::FollowShow && hold_shade,
            through_shows: matches!(tile, LampTile::AmbientGlow | LampTile::LightBridge)
                && through_shows,
        }
    }

    /// Writes the card's state into the stored lamp fields. `Lamp off` keeps the ambient field,
    /// so turning the lamp back on (the phone remote's toggle) restores what it glowed.
    pub fn apply(self, cfg: &mut LightbarConfig) {
        let ambient_mode = if self.through_shows {
            LampMode::Ambient
        } else {
            LampMode::FollowShow
        };
        match self.tile {
            LampTile::FollowShow => {
                cfg.lamp_mode = if self.hold_shade {
                    LampMode::Manual
                } else {
                    LampMode::FollowShow
                };
                cfg.ambient_lamp = AmbientLampMode::Off;
            }
            LampTile::AmbientGlow => {
                cfg.lamp_mode = ambient_mode;
                cfg.ambient_lamp = match self.glow {
                    GlowKind::Fixed => AmbientLampMode::Fixed,
                    GlowKind::SolarSun => AmbientLampMode::DayCycle,
                };
            }
            LampTile::LightBridge => {
                cfg.lamp_mode = ambient_mode;
                cfg.ambient_lamp = AmbientLampMode::LightBridge;
            }
            LampTile::Off => cfg.lamp_mode = LampMode::Off,
        }
    }

    /// This choice with another tile picked (sub-choices kept where they still mean something).
    #[must_use]
    pub fn with_tile(self, tile: LampTile) -> Self {
        Self { tile, ..self }
    }
}

/// Who may take the controller lamp, strongest first: the hoverable priority badge's text.
pub const LAMP_PRIORITY: [&str; 6] = [
    "Blackout",
    "Game",
    "Notification",
    "Show",
    "Ambient",
    "Manual",
];

/// The priority badge's tooltip: the order and what it means.
#[must_use]
pub fn priority_text() -> String {
    format!(
        "Who takes the lamp, strongest first: {}. A stronger owner covers a weaker one while it \
         lasts; the lamp returns when it ends.",
        LAMP_PRIORITY.join(" > ")
    )
}

/// True when a shade chip's colour would not show right now: the lamp is off, glowing ambient
/// all the time, or blending to the ambient glow between shows (`ambient_mix` above zero).
/// The card then switches to holding the shade (Follow Show, hold) so the chip is seen.
#[must_use]
pub fn chip_hidden(cfg: &LightbarConfig, ambient_mix: f32) -> bool {
    match cfg.lamp_mode {
        LampMode::Manual => false,
        LampMode::Off => true,
        LampMode::Ambient => cfg.ambient_lamp != AmbientLampMode::Off,
        LampMode::FollowShow => cfg.ambient_lamp != AmbientLampMode::Off && ambient_mix > 0.01,
    }
}

/// The lamp fields with the Light Bridge's wall-to-controller animation held back until the
/// controller is located inside a projector's light (`bridge_ready`): until then the lamp glows
/// the steady ambient shade instead of animating an orb nobody can see arrive.
#[must_use]
pub fn gate_light_bridge(mut cfg: LightbarConfig, bridge_ready: bool) -> LightbarConfig {
    if !bridge_ready && cfg.ambient_lamp == AmbientLampMode::LightBridge {
        cfg.ambient_lamp = AmbientLampMode::Fixed;
    }
    cfg
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(mode: LampMode, ambient: AmbientLampMode) -> LightbarConfig {
        LightbarConfig {
            lamp_mode: mode,
            ambient_lamp: ambient,
            ..LightbarConfig::default()
        }
    }

    #[test]
    fn every_card_state_round_trips_through_the_stored_fields() {
        let mut seen = 0;
        for tile in LampTile::ALL {
            for glow in GlowKind::ALL {
                for hold_shade in [false, true] {
                    for through_shows in [false, true] {
                        let choice = LampChoice {
                            tile,
                            glow,
                            hold_shade: tile == LampTile::FollowShow && hold_shade,
                            through_shows: matches!(
                                tile,
                                LampTile::AmbientGlow | LampTile::LightBridge
                            ) && through_shows,
                        };
                        // Off keeps the ambient field; start from the Solar glow so Off's glow
                        // sub-choice reads back as written.
                        let mut c = cfg(
                            LampMode::FollowShow,
                            if glow == GlowKind::SolarSun {
                                AmbientLampMode::DayCycle
                            } else {
                                AmbientLampMode::Fixed
                            },
                        );
                        choice.apply(&mut c);
                        let back = LampChoice::from_config(&c);
                        assert_eq!(back.tile, choice.tile, "{choice:?}");
                        assert_eq!(back.hold_shade, choice.hold_shade, "{choice:?}");
                        assert_eq!(back.through_shows, choice.through_shows, "{choice:?}");
                        if tile == LampTile::AmbientGlow || tile == LampTile::Off {
                            assert_eq!(back.glow, choice.glow, "{choice:?}");
                        }
                        seen += 1;
                    }
                }
            }
        }
        assert_eq!(seen, 32);
    }

    #[test]
    fn tiles_write_the_pairs_the_wires_understand() {
        let mut c = LightbarConfig::default();
        let pick = |c: &mut LightbarConfig, t: LampTile| {
            LampChoice::from_config(c).with_tile(t).apply(c);
        };
        pick(&mut c, LampTile::AmbientGlow);
        assert_eq!(
            (c.lamp_mode, c.ambient_lamp),
            (LampMode::FollowShow, AmbientLampMode::Fixed)
        );
        pick(&mut c, LampTile::LightBridge);
        assert_eq!(c.ambient_lamp, AmbientLampMode::LightBridge);
        pick(&mut c, LampTile::Off);
        assert_eq!(
            (c.lamp_mode, c.ambient_lamp),
            (LampMode::Off, AmbientLampMode::LightBridge)
        );
        pick(&mut c, LampTile::FollowShow);
        assert_eq!(
            (c.lamp_mode, c.ambient_lamp),
            (LampMode::FollowShow, AmbientLampMode::Off)
        );
    }

    #[test]
    fn old_pairs_read_as_the_nearest_tile() {
        let read = |m, a| LampChoice::from_config(&cfg(m, a));
        assert_eq!(
            read(LampMode::Manual, AmbientLampMode::LightBridge),
            LampChoice {
                tile: LampTile::FollowShow,
                glow: GlowKind::Fixed,
                hold_shade: true,
                through_shows: false,
            }
        );
        let always = read(LampMode::Ambient, AmbientLampMode::DayCycle);
        assert_eq!(always.tile, LampTile::AmbientGlow);
        assert_eq!(always.glow, GlowKind::SolarSun);
        assert!(always.through_shows);
        let held = read(LampMode::Ambient, AmbientLampMode::Off);
        assert_eq!(held.tile, LampTile::FollowShow);
        assert!(held.hold_shade);
        assert!(!held.through_shows);
        assert_eq!(
            read(LampMode::Off, AmbientLampMode::Fixed).tile,
            LampTile::Off
        );
    }

    #[test]
    fn a_chip_is_hidden_only_when_another_owner_covers_the_shade() {
        assert!(!chip_hidden(
            &cfg(LampMode::Manual, AmbientLampMode::Fixed),
            1.0
        ));
        assert!(chip_hidden(&cfg(LampMode::Off, AmbientLampMode::Off), 0.0));
        assert!(chip_hidden(
            &cfg(LampMode::Ambient, AmbientLampMode::Fixed),
            0.0
        ));
        assert!(!chip_hidden(
            &cfg(LampMode::Ambient, AmbientLampMode::Off),
            0.0
        ));
        assert!(!chip_hidden(
            &cfg(LampMode::FollowShow, AmbientLampMode::Fixed),
            0.0
        ));
        assert!(chip_hidden(
            &cfg(LampMode::FollowShow, AmbientLampMode::Fixed),
            0.5
        ));
        assert!(!chip_hidden(
            &cfg(LampMode::FollowShow, AmbientLampMode::Off),
            1.0
        ));
    }

    #[test]
    fn the_bridge_waits_for_a_located_controller() {
        let bridge = cfg(LampMode::Ambient, AmbientLampMode::LightBridge);
        assert_eq!(
            gate_light_bridge(bridge, false).ambient_lamp,
            AmbientLampMode::Fixed
        );
        assert_eq!(
            gate_light_bridge(bridge, true).ambient_lamp,
            AmbientLampMode::LightBridge
        );
        let solar = cfg(LampMode::Ambient, AmbientLampMode::DayCycle);
        assert_eq!(gate_light_bridge(solar, false), solar);
    }

    #[test]
    fn the_priority_badge_names_every_owner_in_order() {
        let text = priority_text();
        assert!(text.contains("Blackout > Game > Notification > Show > Ambient > Manual"));
        let entries: Vec<TermEntry> =
            serde_json::from_str(TERMS_JSON).unwrap_or_else(|e| panic!("invalid terms: {e}"));
        for tile in LampTile::ALL {
            let expected = entries
                .iter()
                .find(|t| t.name.eq_ignore_ascii_case(tile.label()))
                .unwrap_or_else(|| panic!("missing {} in docs/terms.json", tile.label()));
            assert_eq!(tile.help(), expected.says);
            assert!(!tile.help().is_empty());
            assert!(tile.label().is_ascii());
        }
    }
}
