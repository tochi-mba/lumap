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

/// Ready-to-drop live widgets offered in the Content Library (all 16 regular & Ambient widgets).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WidgetPreset {
    NowPlaying,
    DeviceStatus,
    ClockPulse,
    ClockOrbit,
    ClockAnalog,
    ClockDigital,
    Notifications,
    NoticeGlow,
    TimerPomodoro,
    Countdown,
    MoonSun,
    PhotoFrame,
    QuoteOfDay,
    TodoList,
    MessageBoard,
    WeatherLocal,
}

impl WidgetPreset {
    /// Every widget preset (all 16 unified across regular & Ambient), in library order.
    pub const ALL: [Self; 16] = [
        Self::NowPlaying,
        Self::DeviceStatus,
        Self::ClockPulse,
        Self::ClockOrbit,
        Self::ClockAnalog,
        Self::ClockDigital,
        Self::Notifications,
        Self::NoticeGlow,
        Self::TimerPomodoro,
        Self::Countdown,
        Self::MoonSun,
        Self::PhotoFrame,
        Self::QuoteOfDay,
        Self::TodoList,
        Self::MessageBoard,
        Self::WeatherLocal,
    ];

    const fn widget_kind(self) -> Option<WidgetKind> {
        match self {
            Self::TimerPomodoro => Some(WidgetKind::TimerPomodoro),
            Self::Countdown => Some(WidgetKind::Countdown),
            Self::MoonSun => Some(WidgetKind::MoonSun),
            Self::PhotoFrame => Some(WidgetKind::PhotoFrame),
            Self::QuoteOfDay => Some(WidgetKind::QuoteOfDay),
            Self::TodoList => Some(WidgetKind::TodoList),
            Self::MessageBoard => Some(WidgetKind::MessageBoard),
            Self::WeatherLocal => Some(WidgetKind::WeatherLocal),
            _ => None,
        }
    }

    /// Tile label.
    #[must_use]
    pub fn label(self) -> &'static str {
        if let Some(kind) = self.widget_kind() {
            return kind.label();
        }
        match self {
            Self::NowPlaying => "Now playing",
            Self::DeviceStatus => "Device status",
            Self::ClockPulse => "Pulse clock",
            Self::ClockOrbit => "Orbit clock",
            Self::ClockAnalog => "Clock with hands",
            Self::ClockDigital => "Clock with digits",
            Self::Notifications => "Notifications banner",
            Self::NoticeGlow => "Notifications glow",
            _ => unreachable!(),
        }
    }

    /// Hover hint explaining where the widget works best.
    #[must_use]
    pub fn blurb(self) -> &'static str {
        if let Some(kind) = self.widget_kind() {
            return kind.description();
        }
        match self {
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
            Self::Notifications => {
                "Scrolls incoming computer notifications across a dark band with optional framed photos."
            }
            Self::NoticeGlow => "Ambient halo that swells gently on a far surface whenever a notification arrives.",
            _ => unreachable!(),
        }
    }

    /// Builds a [`SourceKind`] sized to `surface` when placed from the library.
    #[must_use]
    pub fn source_kind(self, project: &Project, surface: &str) -> SourceKind {
        let wide =
            super::super::super::state::ambient::shape_of(project, surface).unwrap_or(0.0) as f32;
        if let Some(kind) = self.widget_kind() {
            // The kind's own words and settings, laid out wide on a long low surface.
            return SourceKind::Widget(WidgetConfig {
                wide: wide > 2.0,
                ..WidgetConfig::preset(kind)
            });
        }
        match self {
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
            _ => unreachable!(),
        }
    }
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
            let dummy = Project::default();
            let src = lumap_core::project::Source {
                id: "preview".into(),
                kind: preset.source_kind(&dummy, ""),
            };
            // A widget that waits for something (a notification, a reading) is shown at work;
            // a wall widget is drawn at a fixed sample moment with its words.
            let wall = match &src.kind {
                SourceKind::Widget(cfg) => {
                    let (w, h) = lumap_sources::widget::widget_size(cfg);
                    Some(lumap_sources::widget::preview_frame(cfg, w, h))
                }
                _ => None,
            };
            let frame = wall
                .or_else(|| lumap_sources::showcase::sample(&src.kind))
                .or_else(|| {
                    lumap_sources::open_source(&src, std::path::Path::new("."))
                        .ok()
                        .and_then(|mut fs| fs.frame(1.5))
                        .map(|f| (*f).clone())
                })
                .unwrap_or_else(|| lumap_sources::Frame::solid(96, 54, [32, 36, 44, 255]));
            ctx.load_texture(
                format!("widget-preview-{preset:?}"),
                downscale(&frame, 96),
                egui::TextureOptions::LINEAR,
            )
        })
        .clone()
}
