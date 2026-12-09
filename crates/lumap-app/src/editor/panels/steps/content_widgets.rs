//! Built-in live widgets for Step 3 Content Library: presets, preview thumbnails, and
//! auto-sizing helper so widgets fit crisp onto any surface on click or drag-and-drop.

use super::super::super::thumbs::downscale;
use super::super::super::Editor;
use eframe::egui;
use lumap_core::project::{
    BannerLook, ClockFace, DeviceStatus, NowPlaying, PictureFrame, Project, SourceKind,
    NOTICE_IMAGE_PEAK,
};
use std::collections::HashMap;

/// Ready-to-drop live widgets offered in the Content Library.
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
}

impl WidgetPreset {
    /// Every widget preset, in library order.
    pub const ALL: [Self; 8] = [
        Self::NowPlaying,
        Self::DeviceStatus,
        Self::ClockPulse,
        Self::ClockOrbit,
        Self::ClockAnalog,
        Self::ClockDigital,
        Self::Notifications,
        Self::NoticeGlow,
    ];

    /// Tile label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::NowPlaying => "Now playing",
            Self::DeviceStatus => "Device status",
            Self::ClockPulse => "Pulse clock",
            Self::ClockOrbit => "Orbit clock",
            Self::ClockAnalog => "Clock with hands",
            Self::ClockDigital => "Clock with digits",
            Self::Notifications => "Notifications banner",
            Self::NoticeGlow => "Notifications glow",
        }
    }

    /// Hover hint explaining where the widget works best.
    #[must_use]
    pub fn blurb(self) -> &'static str {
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
        }
    }

    /// Builds a [`SourceKind`] sized to `surface` when placed from the library.
    #[must_use]
    pub fn source_kind(self, project: &Project, surface: &str) -> SourceKind {
        let wide =
            super::super::super::state::ambient::shape_of(project, surface).unwrap_or(0.0) as f32;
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
        }
    }
}

/// Applies `preset` to `surface`, reusing a matching existing source or creating a fresh one.
pub fn apply_widget(editor: &mut Editor, preset: WidgetPreset, surface: &str) -> String {
    let kind = preset.source_kind(&editor.project, surface);
    match editor.project.sources.iter().find(|s| s.kind == kind) {
        Some(existing) => existing.id.clone(),
        None => editor.add_source(kind),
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
            let frame = lumap_sources::open_source(&src, std::path::Path::new("."))
                .ok()
                .and_then(|mut fs| fs.frame(1.5))
                .map_or_else(
                    || lumap_sources::Frame::solid(96, 54, [32, 36, 44, 255]),
                    |f| (*f).clone(),
                );
            ctx.load_texture(
                format!("widget-preview-{preset:?}"),
                downscale(&frame, 96),
                egui::TextureOptions::LINEAR,
            )
        })
        .clone()
}
