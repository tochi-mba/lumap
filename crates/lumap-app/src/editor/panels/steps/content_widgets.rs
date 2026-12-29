//! Built-in live widgets for Step 3 Content Library: presets, preview thumbnails, and
//! auto-sizing helper so widgets fit crisp onto any surface on click or drag-and-drop.

use super::super::super::thumbs::downscale;
use super::super::super::Editor;
use super::content::{add_tile, grid, matches_query, Tile};
use super::library_menu::LibraryMenu;
use crate::editor::panels::PanelState;
use eframe::egui;
use lumap_core::library::{self, Item, Kind};
use lumap_core::project::{
    widget::{WidgetConfig, WidgetKind},
    BannerLook, ClockFace, DeviceStatus, NowPlaying, PictureFrame, Project, SourceKind,
    NOTICE_IMAGE_PEAK,
};
use std::collections::HashMap;

/// Plain-language groups that live widgets are sorted into in the Content Library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WidgetGroup {
    /// Time-of-day clock faces.
    Clocks,
    /// Timers, countdowns, calendar, habits, weather, and breathing pace.
    TimeAndDates,
    /// Currently playing song, sound visuals, and lyrics.
    Music,
    /// Daily quotes, checklists, and wall notes.
    WordsAndLists,
    /// Slideshow frame backed by a local photo folder.
    Photos,
    /// Battery, signal, system meters, and home status badges.
    ThisComputer,
    /// Incoming notification banner and ambient glow.
    Notifications,
}

impl WidgetGroup {
    /// Every widget group, in the order shown in the Content Library.
    pub const ALL: [Self; 7] = [
        Self::Clocks,
        Self::TimeAndDates,
        Self::Music,
        Self::WordsAndLists,
        Self::Photos,
        Self::ThisComputer,
        Self::Notifications,
    ];

    /// Heading shown above the group in the Content Library.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Clocks => "Clocks",
            Self::TimeAndDates => "Time & dates",
            Self::Music => "Music",
            Self::WordsAndLists => "Words & lists",
            Self::Photos => "Photos",
            Self::ThisComputer => "This computer",
            Self::Notifications => "Notifications",
        }
    }
}

/// Number of built-in widgets that are not room widgets (clocks, music, devices, notifications).
const BUILTIN_WIDGET_COUNT: usize = 12;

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
    pub const ALL: [Self; BUILTIN_WIDGET_COUNT + WidgetKind::ALL.len()] = {
        let builtins = [
            Self::NowPlaying,
            Self::DeviceStatus,
            Self::ClockPulse,
            Self::ClockOrbit,
            Self::ClockAnalog,
            Self::ClockDigital,
            Self::ClockWords,
            Self::ClockSplitFlap,
            Self::ClockSunHorizon,
            Self::ClockBauhaus,
            Self::Notifications,
            Self::NoticeGlow,
        ];
        let mut all = [Self::NowPlaying; BUILTIN_WIDGET_COUNT + WidgetKind::ALL.len()];
        let mut i = 0;
        while i < BUILTIN_WIDGET_COUNT {
            all[i] = builtins[i];
            i += 1;
        }
        let mut k = 0;
        while k < WidgetKind::ALL.len() {
            all[BUILTIN_WIDGET_COUNT + k] = Self::Widget(WidgetKind::ALL[k]);
            k += 1;
        }
        all
    };

    /// The shared shelf entry in [`lumap_core::library`] for this widget preset.
    #[must_use]
    pub const fn library_item(self) -> Item {
        match self {
            Self::NowPlaying => Item::NowPlaying,
            Self::DeviceStatus => Item::DeviceStatus,
            Self::ClockPulse => Item::Clock(ClockFace::Pulse),
            Self::ClockOrbit => Item::Clock(ClockFace::Orbit),
            Self::ClockAnalog => Item::Clock(ClockFace::Analog),
            Self::ClockDigital => Item::Clock(ClockFace::Digital),
            Self::ClockWords => Item::Clock(ClockFace::Word),
            Self::ClockSplitFlap => Item::Clock(ClockFace::SplitFlip),
            Self::ClockSunHorizon => Item::Clock(ClockFace::SolarHorizon),
            Self::ClockBauhaus => Item::Clock(ClockFace::Bauhaus),
            Self::Notifications => Item::Notifications,
            Self::NoticeGlow => Item::NoticeGlow,
            Self::Widget(kind) => Item::Widget(kind),
        }
    }

    /// Converts a [`Kind::Widget`] entry from [`lumap_core::library`] into its [`WidgetPreset`].
    #[must_use]
    pub const fn from_library_item(item: Item) -> Option<Self> {
        match item {
            Item::NowPlaying => Some(Self::NowPlaying),
            Item::DeviceStatus => Some(Self::DeviceStatus),
            Item::Clock(ClockFace::Pulse) => Some(Self::ClockPulse),
            Item::Clock(ClockFace::Orbit) => Some(Self::ClockOrbit),
            Item::Clock(ClockFace::Analog) => Some(Self::ClockAnalog),
            Item::Clock(ClockFace::Digital) => Some(Self::ClockDigital),
            Item::Clock(ClockFace::Word) => Some(Self::ClockWords),
            Item::Clock(ClockFace::SplitFlip) => Some(Self::ClockSplitFlap),
            Item::Clock(ClockFace::SolarHorizon) => Some(Self::ClockSunHorizon),
            Item::Clock(ClockFace::Bauhaus) => Some(Self::ClockBauhaus),
            Item::Notifications => Some(Self::Notifications),
            Item::NoticeGlow => Some(Self::NoticeGlow),
            Item::Widget(kind) => Some(Self::Widget(kind)),
            _ => None,
        }
    }

    /// Which group this widget belongs to in the Content Library.
    #[must_use]
    pub const fn group(self) -> WidgetGroup {
        match self {
            Self::ClockPulse
            | Self::ClockOrbit
            | Self::ClockAnalog
            | Self::ClockDigital
            | Self::ClockWords
            | Self::ClockSplitFlap
            | Self::ClockSunHorizon
            | Self::ClockBauhaus => WidgetGroup::Clocks,
            Self::Widget(
                WidgetKind::TimerPomodoro
                | WidgetKind::Countdown
                | WidgetKind::MoonSun
                | WidgetKind::WeatherLocal
                | WidgetKind::DayAgenda
                | WidgetKind::HabitGrid
                | WidgetKind::BreathPacer,
            ) => WidgetGroup::TimeAndDates,
            Self::NowPlaying | Self::Widget(WidgetKind::AudioScope | WidgetKind::KineticType) => {
                WidgetGroup::Music
            }
            Self::Widget(
                WidgetKind::QuoteOfDay | WidgetKind::TodoList | WidgetKind::MessageBoard,
            ) => WidgetGroup::WordsAndLists,
            Self::Widget(WidgetKind::PhotoFrame) => WidgetGroup::Photos,
            Self::DeviceStatus | Self::Widget(WidgetKind::SystemHud | WidgetKind::StatusTiles) => {
                WidgetGroup::ThisComputer
            }
            Self::Notifications | Self::NoticeGlow => WidgetGroup::Notifications,
        }
    }

    /// Earlier names and plain words that still find this widget in Library search.
    #[must_use]
    pub const fn aliases(self) -> &'static [&'static str] {
        match self {
            Self::DeviceStatus => &["Device status", "phone battery", "laptop battery"],
            Self::ClockSplitFlap => &["tiles", "flip clock"],
            Self::NowPlaying => &["music", "track", "song"],
            Self::Widget(WidgetKind::AudioScope) => &["music visualizer", "sound bars"],
            Self::Widget(WidgetKind::SystemHud) => &["computer meters", "cpu", "memory", "disk"],
            Self::Widget(WidgetKind::StatusTiles) => &["home status", "badges"],
            Self::Widget(WidgetKind::KineticType) => &["song lyrics"],
            _ => &[],
        }
    }

    /// Tile label, read from [`lumap_core::library::Item::name`].
    #[must_use]
    pub fn label(self) -> &'static str {
        self.library_item().name()
    }

    /// Hover hint explaining where the widget works best, read from [`lumap_core::library::Item::line`].
    #[must_use]
    pub fn blurb(self) -> &'static str {
        self.library_item().line()
    }

    /// Whether lowercase `query` matches this widget's name, group, blurb, or old aliases.
    #[must_use]
    pub fn matches_search(self, query: &str) -> bool {
        let details = format!(
            "widget {} {} {}",
            self.group().label(),
            self.blurb(),
            self.aliases().join(" ")
        );
        matches_query(query, self.label(), &details)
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

/// Renders the Library's Live widgets section grouped under keyboard-foldable Studio headers.
pub(super) fn render_section(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    query: &str,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>) {
    let matching: Vec<WidgetPreset> = library::of(Kind::Widget)
        .filter_map(WidgetPreset::from_library_item)
        .filter(|p| p.matches_search(query))
        .collect();
    if matching.is_empty() {
        return (false, None);
    }
    let mut clicked = None;
    crate::theme::section_header(ui, &format!("Live widgets ({})", matching.len()));
    for group in WidgetGroup::ALL {
        let items: Vec<WidgetPreset> = matching
            .iter()
            .copied()
            .filter(|p| p.group() == group)
            .collect();
        if items.is_empty() {
            continue;
        }
        render_group(ui, editor, state, query, menu, &mut clicked, group, &items);
    }
    (true, clicked)
}

#[allow(clippy::too_many_arguments)]
fn render_group(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    query: &str,
    menu: &mut LibraryMenu,
    clicked: &mut Option<Tile>,
    group: WidgetGroup,
    items: &[WidgetPreset],
) {
    let id = ui.make_persistent_id(("lumap-library-widget-group", group));
    let mut open = ui.data_mut(|d| d.get_temp::<bool>(id)).unwrap_or(true);
    let shown_open = open || !query.is_empty();
    let title = format!("{} ({})", group.label(), items.len());
    let header = crate::theme::section_line(ui, &title, shown_open);
    if header.has_focus() {
        ui.painter().rect_stroke(
            header.rect,
            4.0,
            egui::Stroke::new(1.0, crate::theme::SIGNAL),
            egui::StrokeKind::Inside,
        );
    }
    let rect = ui.available_rect_before_wrap();
    ui.painter().hline(
        rect.x_range(),
        header.rect.bottom() + 1.0,
        egui::Stroke::new(1.0, crate::theme::LINE),
    );
    if header.clicked() && query.is_empty() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    if shown_open {
        ui.add_space(2.0);
        grid(ui, |ui| {
            for &preset in items {
                let lib = &mut state.library;
                add_tile(
                    ui,
                    editor,
                    menu,
                    clicked,
                    Tile::Widget(preset),
                    preset.label(),
                    preset.blurb(),
                    |ctx| {
                        let h = preview_texture(ctx, &mut lib.widgets, preset);
                        let [w, hp] = h.size();
                        Some((h.id(), (w as u32, hp as u32)))
                    },
                );
            }
        });
    }
    ui.add_space(4.0);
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
        assert_eq!(
            WidgetPreset::ALL.len(),
            BUILTIN_WIDGET_COUNT + WidgetKind::ALL.len()
        );
        let from_library: Vec<WidgetPreset> = library::of(Kind::Widget)
            .filter_map(WidgetPreset::from_library_item)
            .collect();
        assert_eq!(from_library, WidgetPreset::ALL);
        for preset in WidgetPreset::ALL {
            assert_eq!(
                WidgetPreset::from_library_item(preset.library_item()),
                Some(preset)
            );
        }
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

    #[test]
    fn every_preset_belongs_to_exactly_one_group_and_aliases_match_search() {
        let mut seen: HashMap<WidgetPreset, usize> = HashMap::new();
        for group in WidgetGroup::ALL {
            let members: Vec<WidgetPreset> = WidgetPreset::ALL
                .into_iter()
                .filter(|p| p.group() == group)
                .collect();
            assert!(!members.is_empty(), "{group:?} should not be empty");
            for preset in members {
                *seen.entry(preset).or_insert(0) += 1;
            }
        }
        assert_eq!(seen.len(), WidgetPreset::ALL.len());
        for preset in WidgetPreset::ALL {
            assert_eq!(
                seen.get(&preset).copied(),
                Some(1),
                "{preset:?} must appear in exactly one group"
            );
        }
        // Old name "Device status" still finds the renamed "Battery & Wi-Fi" preset.
        assert_eq!(WidgetPreset::DeviceStatus.label(), "Battery & Wi-Fi");
        assert!(WidgetPreset::DeviceStatus.matches_search("device status"));
        // Avoid "tiles" jargon in Split flap clock blurb while keeping it searchable.
        assert!(!WidgetPreset::ClockSplitFlap.blurb().contains("tiles"));
        assert!(WidgetPreset::ClockSplitFlap.matches_search("tiles"));
        for preset in &WidgetPreset::ALL[..BUILTIN_WIDGET_COUNT] {
            let blurb = preset.blurb().to_ascii_lowercase();
            for jargon in ["hud", "tiles", "scope", "kinetic"] {
                assert!(
                    !blurb.contains(jargon),
                    "{} blurb contains jargon `{jargon}`: {}",
                    preset.label(),
                    preset.blurb()
                );
            }
        }
    }
}
