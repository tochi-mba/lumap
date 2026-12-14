//! Built-in live widgets for Step 3 Content Library: presets, preview thumbnails, and
//! auto-sizing helper so widgets fit crisp onto any surface on click or drag-and-drop.

use super::super::super::thumbs::downscale;
use eframe::egui;
use lumap_core::project::{
    widget::{WidgetConfig, WidgetKind},
    BannerLook, ClockFace, DeviceStatus, NowPlaying, PictureFrame, Project, SourceKind,
    NOTICE_IMAGE_PEAK,
};
use std::collections::HashMap;

/// The presets that are not room widgets: the music, the devices, the clocks and the
/// notifications, in library order.
const FIXED: [WidgetPreset; 12] = [
    WidgetPreset::NowPlaying,
    WidgetPreset::DeviceStatus,
    WidgetPreset::ClockPulse,
    WidgetPreset::ClockOrbit,
    WidgetPreset::ClockAnalog,
    WidgetPreset::ClockDigital,
    WidgetPreset::ClockWords,
    WidgetPreset::ClockSplitFlap,
    WidgetPreset::ClockSunHorizon,
    WidgetPreset::ClockBauhaus,
    WidgetPreset::Notifications,
    WidgetPreset::NoticeGlow,
];

/// Ready-to-drop live widgets offered in the Content Library: the clocks, the music, the
/// devices and the notifications, then every room widget kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WidgetPreset {
    NowPlaying,
    DeviceStatus,
    ClockPulse,
    ClockOrbit,
    ClockAnalog,
    ClockDigital,
    ClockWords,
    ClockSplitFlap,
    ClockSunHorizon,
    ClockBauhaus,
    Notifications,
    NoticeGlow,
    /// A room widget (timer, photo frame, agenda, scope...) with its kind's own settings.
    Widget(WidgetKind),
}

impl WidgetPreset {
    /// Every widget preset, in library order: built from [`WidgetKind::ALL`], so a new room
    /// widget kind gets its tile by itself.
    pub const ALL: [Self; FIXED.len() + WidgetKind::ALL.len()] = {
        let mut all = [Self::NowPlaying; FIXED.len() + WidgetKind::ALL.len()];
        let mut i = 0;
        while i < FIXED.len() {
            all[i] = FIXED[i];
            i += 1;
        }
        let mut k = 0;
        while k < WidgetKind::ALL.len() {
            all[FIXED.len() + k] = Self::Widget(WidgetKind::ALL[k]);
            k += 1;
        }
        all
    };

    /// Tile label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Widget(kind) => kind.label(),
            Self::NowPlaying => "Now playing",
            Self::DeviceStatus => "Device status",
            Self::ClockPulse => "Pulse clock",
            Self::ClockOrbit => "Orbit clock",
            Self::ClockAnalog => "Clock with hands",
            Self::ClockDigital => "Clock with digits",
            Self::ClockWords => "Word clock",
            Self::ClockSplitFlap => "Split flap clock",
            Self::ClockSunHorizon => "Sun horizon clock",
            Self::ClockBauhaus => "Bauhaus clock",
            Self::Notifications => "Notifications banner",
            Self::NoticeGlow => "Notifications glow",
        }
    }

    /// Hover hint explaining where the widget works best.
    #[must_use]
    pub fn blurb(self) -> &'static str {
        match self {
            Self::Widget(kind) => kind.description(),
            Self::NowPlaying => {
                "Shows the track playing on your laptop, live spectrum visualizer, and speaker volume."
            }
            Self::DeviceStatus => {
                "Live laptop battery, Wi-Fi signal, and linked phone battery drawn cleanly in light."
            }
            Self::ClockPulse => "Clean hours, minutes, and a breathing seconds pulse for a wall or recess.",
            Self::ClockOrbit => "Minimalist orbital ring clock ticking down the minute in gold.",
            Self::ClockAnalog => "Classic illuminated clock hands for round bowls, doors, or frames.",
            Self::ClockDigital => "Crisp digital readout that adapts to tall or wide surfaces.",
            Self::ClockWords => "Spells the time in lit words on a soft board of letters, to five minutes.",
            Self::ClockSplitFlap => "Amber split-flap tiles that fall at each minute, wide for a shelf.",
            Self::ClockSunHorizon => "The day's arc of daylight with the sun riding it, and the time beneath.",
            Self::ClockBauhaus => "A Swiss poster: an oversized hour, a dial wedge and a minute bar, wide.",
            Self::Notifications => {
                "Scrolls incoming computer notifications across a dark band with optional framed photos."
            }
            Self::NoticeGlow => "Ambient halo that swells gently on a far surface whenever a notification arrives.",
        }
    }

    /// Builds a [`SourceKind`] sized to `surface` when placed from the library.
    #[must_use]
    pub fn source_kind(self, project: &Project, surface: &str) -> SourceKind {
        let wide =
            super::super::super::state::ambient::shape_of(project, surface).unwrap_or(0.0) as f32;
        match self {
            // The kind's own words and settings, laid out wide on a long low surface.
            Self::Widget(kind) => SourceKind::Widget(WidgetConfig {
                wide: wide > 2.0,
                ..WidgetConfig::preset(kind)
            }),
            Self::NowPlaying => SourceKind::NowPlaying(NowPlaying {
                wide,
                ..NowPlaying::default()
            }),
            Self::DeviceStatus => SourceKind::DeviceStatus(DeviceStatus {
                wide,
                ..DeviceStatus::default()
            }),
            Self::ClockPulse => SourceKind::Clock {
                face: ClockFace::Pulse,
                seconds: true,
                hours24: false,
                color: [1.0, 0.91, 0.74, 0.95],
                glow: 0.28,
                wide: false,
            },
            Self::ClockOrbit => SourceKind::Clock {
                face: ClockFace::Orbit,
                seconds: true,
                hours24: false,
                color: [1.0, 0.93, 0.78, 0.95],
                glow: 0.26,
                wide: false,
            },
            Self::ClockAnalog => SourceKind::Clock {
                face: ClockFace::Analog,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.20,
                wide: false,
            },
            Self::ClockDigital => SourceKind::Clock {
                face: ClockFace::Digital,
                seconds: true,
                hours24: false,
                color: [1.0; 4],
                glow: 0.22,
                wide: wide > 1.8,
            },
            Self::ClockWords
            | Self::ClockSplitFlap
            | Self::ClockSunHorizon
            | Self::ClockBauhaus => self.art_clock(),
            Self::Notifications => SourceKind::Notifications {
                speed: 2.0,
                color: [1.0, 0.85, 0.58, 0.95],
                passes: 2,
                wide: if wide > 0.5 { wide } else { 3.5 },
                images: true,
                image_peak: NOTICE_IMAGE_PEAK,
                picture: PictureFrame::default(),
                banner: BannerLook::default(),
            },
            Self::NoticeGlow => SourceKind::NoticeGlow {
                color: [1.0, 0.80, 0.48, 1.0],
                peak: 0.75,
                speed: 2.0,
                passes: 2,
                wide: 3.5,
                images: true,
                style: BannerLook::default().style,
            },
        }
    }

    /// The four art clock faces, each in the colour and glow it reads best in; Split flap and
    /// Bauhaus are drawn wide, for a shelf or the space under a cabinet.
    fn art_clock(self) -> SourceKind {
        let (face, color, glow, seconds, wide) = match self {
            Self::ClockWords => (ClockFace::Word, [1.0, 0.94, 0.82, 1.0], 0.30, false, false),
            Self::ClockSplitFlap => (
                ClockFace::SplitFlip,
                [1.0, 0.78, 0.36, 1.0],
                0.25,
                false,
                true,
            ),
            Self::ClockSunHorizon => (
                ClockFace::SolarHorizon,
                [1.0, 0.84, 0.52, 1.0],
                0.5,
                true,
                false,
            ),
            _ => (ClockFace::Bauhaus, [1.0, 0.45, 0.28, 1.0], 0.2, true, true),
        };
        SourceKind::Clock {
            face,
            seconds,
            hours24: true,
            color,
            glow,
            wide,
        }
    }
}

/// The picture a preset's library tile shows, full size: a widget that waits for something,
/// a clock or a wall widget is the showcase's sample of it at work; anything else is opened
/// and drawn at 1.5 s.
#[must_use]
pub fn preview_frame(preset: WidgetPreset) -> lumap_sources::Frame {
    let src = lumap_core::project::Source {
        id: "preview".into(),
        kind: preset.source_kind(&Project::default(), ""),
    };
    lumap_sources::showcase::sample(&src.kind)
        .or_else(|| {
            lumap_sources::open_source(&src, std::path::Path::new("."))
                .ok()
                .and_then(|mut fs| fs.frame(1.5))
                .map(|f| (*f).clone())
        })
        .unwrap_or_else(|| lumap_sources::Frame::solid(96, 54, [32, 36, 44, 255]))
}

/// Cached static thumbnail preview rendered once per preset.
pub fn preview_texture(
    ctx: &egui::Context,
    cache: &mut HashMap<WidgetPreset, egui::TextureHandle>,
    preset: WidgetPreset,
) -> egui::TextureHandle {
    cache
        .entry(preset)
        .or_insert_with(|| {
            ctx.load_texture(
                format!("widget-preview-{preset:?}"),
                downscale(&preview_frame(preset), 96),
                egui::TextureOptions::LINEAR,
            )
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_widget_tile_is_lit() {
        for preset in WidgetPreset::ALL {
            let frame = preview_frame(preset);
            let lit = lumap_sources::showcase::lit_pixels(&frame);
            let all = (frame.width * frame.height) as usize;
            assert!(
                lit * 50 > all,
                "{}: {lit} of {all} pixels lit, 2 percent is {}",
                preset.label(),
                all / 50
            );
        }
    }

    #[test]
    fn every_room_widget_kind_has_a_preset_that_places_it() {
        for kind in WidgetKind::ALL {
            let preset = WidgetPreset::Widget(kind);
            assert!(WidgetPreset::ALL.contains(&preset), "{kind:?} has a tile");
            assert_eq!(preset.label(), kind.label());
            assert_eq!(preset.blurb(), kind.description());
            match preset.source_kind(&Project::default(), "") {
                SourceKind::Widget(cfg) => assert_eq!(cfg.kind, kind),
                other => panic!("{kind:?}: {other:?}"),
            }
        }
        assert_eq!(WidgetPreset::ALL.len(), FIXED.len() + WidgetKind::ALL.len());
    }

    #[test]
    fn the_art_clocks_have_presets_and_two_go_wide() {
        let wide = |p: WidgetPreset| match p.source_kind(&Project::default(), "") {
            SourceKind::Clock { wide, glow, .. } => {
                assert!(glow > 0.0, "{} glows", p.label());
                wide
            }
            other => panic!("{}: {other:?}", p.label()),
        };
        assert!(!wide(WidgetPreset::ClockWords));
        assert!(wide(WidgetPreset::ClockSplitFlap));
        assert!(!wide(WidgetPreset::ClockSunHorizon));
        assert!(wide(WidgetPreset::ClockBauhaus));
        let labels: std::collections::HashSet<_> =
            WidgetPreset::ALL.iter().map(|p| p.label()).collect();
        assert_eq!(
            labels.len(),
            WidgetPreset::ALL.len(),
            "every tile named apart"
        );
    }
}
