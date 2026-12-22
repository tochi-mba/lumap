//! Sample pictures of the live widgets that show nothing until something happens: a
//! notifications banner with no notification is clear glass, and a status panel or a track
//! card on a computer that cannot be read says little. The content library shows these
//! instead, so a tile says what the widget looks like at work: a banner mid-sweep, the glow
//! swelling, a laptop at 84 % and a track playing.
//!
//! Nothing here touches the real notification queue or reads the computer: the samples are
//! handed straight to their own sources.

use crate::banner::{self, BannerSource};
use crate::live_input::device_status::{self, FakeStatus, Phone, Power, Reading, Wifi};
use crate::live_input::notices::Notice;
use crate::live_input::now_playing::{self, FakeMedia, MediaReading, Track, Volume};
use crate::notice_glow::{self, NoticeGlowSource};
use crate::now_playing::NowPlayingSource;
use crate::status::DeviceStatusSource;
use crate::{timepiece, widget, Frame, FrameSource};
use lumap_core::project::{SourceKind, WidgetConfig, WidgetKind};
use lumap_core::sun::SunTimes;
use std::sync::Arc;

/// The notification the banner and the glow are shown with.
fn sample_notice() -> Notice {
    Notice {
        seq: 0,
        app: "Messages".into(),
        title: "Sam".into(),
        body: "Doors open at eight - see you there!".into(),
        picture: None,
    }
}

/// The reading the status panel is shown with.
fn sample_reading() -> Reading {
    Reading {
        laptop: Some(Power {
            percent: 84,
            plugged: false,
        }),
        wifi: Some(Wifi {
            connected: true,
            signal: Some(78),
            mbps: Some(120.0),
            ssid: None,
        }),
        phone: Phone::Battery(Power {
            percent: 62,
            plugged: true,
        }),
        energy_saver: false,
    }
}

/// The track the track card is shown with.
fn sample_media() -> MediaReading {
    MediaReading {
        track: Some(Track {
            title: "Golden Hour".into(),
            artist: "The Lanterns".into(),
            app: "Spotify".into(),
            playing: true,
            position_s: 84.0,
            length_s: 210.0,
            art: None,
        }),
        volume: Some(Volume {
            percent: 64,
            muted: false,
        }),
        peak: 0.6,
        sampled_at: None,
    }
}

/// The moment a clock is shown at in the library: ten past ten on the hour, the hands framing
/// the face and the Orbit's whole ring of seconds lit as the minute turns.
pub const SAMPLE_CLOCK_SECONDS: f64 = 10.0 * 3600.0 + 8.0 * 60.0;

/// The day a sun horizon is shown on: a long summer day, sunrise 04:45 and sunset 21:15, so
/// the arc of daylight stands tall and wide.
const SAMPLE_SUN: SunTimes = SunTimes {
    sunrise: 4.75,
    sunset: 21.25,
};

/// The to-do list a to-do widget is shown with: four long items, one done.
const SAMPLE_TODO: &str = "[x] Scan the living room wall\n[ ] Check the focus on every edge\n\
                           [ ] Pick the songs for tonight\n[ ] Go live before the guests arrive";

/// The note a message board with nothing on it is shown with.
const SAMPLE_NOTE: &str = "Dinner at eight. Back soon!";

/// A clock at [`SAMPLE_CLOCK_SECONDS`], at the size its source draws.
fn clock_sample(kind: &SourceKind) -> Option<Frame> {
    let look = timepiece::Look::of(kind)?;
    Some(timepiece::draw_with_sun(
        look,
        SAMPLE_CLOCK_SECONDS,
        look.size(),
        None,
        Some(SAMPLE_SUN),
    ))
}

/// A wall widget at its sample moment with its words; a to-do list with a full sample list,
/// an empty message board with a note, and a photo frame with a sample photo in it, since no
/// folder of the user's photos is read for a library tile.
fn widget_sample(cfg: &WidgetConfig) -> Frame {
    let mut cfg = cfg.clone();
    match cfg.kind {
        WidgetKind::TodoList => {
            cfg.path.clear();
            cfg.text = SAMPLE_TODO.into();
        }
        WidgetKind::MessageBoard if cfg.text.trim().is_empty() => cfg.text = SAMPLE_NOTE.into(),
        WidgetKind::PhotoFrame => {
            cfg.path.clear();
            cfg.text.clear();
        }
        _ => {}
    }
    let (w, h) = widget::widget_size(&cfg);
    let mut frame = widget::preview_frame(&cfg, w, h);
    if cfg.kind == WidgetKind::PhotoFrame {
        paint_sample_photo(&mut frame);
    }
    frame
}

/// Paints a sample photo, a sunset over hills, into the body of a widget frame (below the
/// title, inside the margin, as the photo frame lays a photo out).
fn paint_sample_photo(frame: &mut Frame) {
    let (w, h) = (frame.width as f32, frame.height as f32);
    let pad = (h * 0.08).max(4.0);
    let title = (h * 0.075).clamp(9.0, 24.0);
    let top = pad + title * 0.5 + title * 1.1;
    let (x0, y0, x1, y1) = (pad, top, w - pad, h - pad);
    let (pw, ph) = (x1 - x0, y1 - y0);
    for y in 0..frame.height {
        for x in 0..frame.width {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            if fx < x0 || fx > x1 || fy < y0 || fy > y1 {
                continue;
            }
            let (u, v) = ((fx - x0) / pw, (fy - y0) / ph);
            let hill = 0.68 + 0.08 * (u * 7.0).sin() + 0.05 * (u * 17.0 + 1.0).sin();
            let sun = ((u - 0.62).powi(2) + ((v - 0.5) * ph / pw).powi(2)).sqrt();
            let rgb = if v > hill {
                [70.0, 52.0, 88.0]
            } else if sun < 0.07 {
                [255.0, 236.0, 190.0]
            } else {
                // Warm at the horizon, deep blue overhead.
                let t = (v / hill).clamp(0.0, 1.0);
                [60.0 + 195.0 * t, 70.0 + 90.0 * t, 150.0 - 60.0 * t]
            };
            let i = ((y * frame.width + x) * 4) as usize;
            for (c, value) in rgb.iter().enumerate() {
                frame.rgba[i + c] = value.round().clamp(0.0, 255.0) as u8;
            }
            frame.rgba[i + 3] = 230;
        }
    }
}

/// How many pixels of `frame` give off light: bright enough and opaque enough to see on a
/// wall.
#[must_use]
pub fn lit_pixels(frame: &Frame) -> usize {
    frame
        .rgba
        .chunks_exact(4)
        .filter(|p| u32::from(p[0].max(p[1]).max(p[2])) * u32::from(p[3]) >= 24 * 255)
        .count()
}

/// The frame of `source` with the most light among those at `times` (asked in order, as a
/// show would).
fn brightest(source: &mut dyn FrameSource, times: impl Iterator<Item = f64>) -> Option<Frame> {
    let mut best: Option<(usize, Arc<Frame>)> = None;
    for t in times {
        if let Some(frame) = source.frame(t) {
            let lit = lit_pixels(&frame);
            if best.as_ref().is_none_or(|(most, _)| lit > *most) {
                best = Some((lit, frame));
            }
        }
    }
    best.map(|(_, frame)| (*frame).clone())
}

/// A sample picture of `kind` at work, for the widgets that need something to happen first,
/// and for the clocks and wall widgets at a fixed sample moment, so a library tile is the same
/// every time it is drawn; `None` for every other kind, which shows itself well enough when
/// simply opened.
#[must_use]
pub fn sample(kind: &SourceKind) -> Option<Frame> {
    match kind {
        SourceKind::Notifications { .. } => {
            let look = banner::Look::of(kind)?;
            let notice = sample_notice();
            let crossing = banner::crossing(&look, banner::fonts().as_ref(), &notice);
            let mut source = BannerSource::new(look);
            source.show_next(notice);
            // Through its first pass, from coming in to going out.
            brightest(&mut source, (0..10).map(|k| crossing * f64::from(k) / 10.0))
        }
        SourceKind::NoticeGlow { .. } => {
            let mut source = NoticeGlowSource::new(notice_glow::Look::of(kind)?);
            source.arrive_at(0.0, &sample_notice());
            brightest(&mut source, (1..=24).map(|k| f64::from(k) * 0.25))
        }
        SourceKind::DeviceStatus(look) => {
            let device = Arc::new(FakeStatus::new(sample_reading()));
            let feed = Box::new(device_status::Direct::new(device));
            let mut source = DeviceStatusSource::with_feed(look.clone(), feed);
            brightest(&mut source, (1..=8).map(|k| f64::from(k) * 0.5))
        }
        SourceKind::NowPlaying(look) => {
            let reader = Arc::new(FakeMedia::new(sample_media()));
            let feed = Box::new(now_playing::Direct::new(reader));
            let mut source = NowPlayingSource::with_feed(look.clone(), feed);
            brightest(&mut source, (1..=8).map(|k| f64::from(k) * 0.5))
        }
        SourceKind::Clock { .. } => clock_sample(kind),
        SourceKind::Widget(cfg) => Some(widget_sample(cfg)),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{BannerLook, DeviceStatus, NowPlaying, PictureFrame};

    fn kinds() -> [SourceKind; 4] {
        [
            SourceKind::Notifications {
                speed: 2.0,
                color: [1.0, 0.85, 0.58, 0.95],
                passes: 2,
                wide: 3.5,
                images: true,
                image_peak: lumap_core::project::NOTICE_IMAGE_PEAK,
                picture: PictureFrame::default(),
                banner: BannerLook::default(),
            },
            SourceKind::NoticeGlow {
                color: [1.0, 0.80, 0.48, 1.0],
                peak: 0.75,
                speed: 2.0,
                passes: 2,
                wide: 3.5,
                images: true,
                style: BannerLook::default().style,
            },
            SourceKind::DeviceStatus(DeviceStatus::default()),
            SourceKind::NowPlaying(NowPlaying::default()),
        ]
    }

    #[test]
    fn a_widget_that_waits_for_something_is_shown_at_work_and_lit() {
        for kind in kinds() {
            let shown = sample(&kind).unwrap();
            assert!(shown.is_consistent(), "{kind:?}");
            let lit = lit_pixels(&shown);
            assert!(lit > 0, "{kind:?} shows something");
        }
    }

    #[test]
    fn a_clock_and_a_wall_widget_are_shown_at_their_sample_moment() {
        let clock: SourceKind =
            serde_json::from_value(serde_json::json!({"kind": "clock", "face": "bauhaus"}))
                .unwrap();
        let a = sample(&clock).unwrap();
        assert_eq!(a, sample(&clock).unwrap(), "the same every time");
        assert!(lit_pixels(&a) > 0);
        let todo = SourceKind::Widget(WidgetConfig::preset(WidgetKind::TodoList));
        assert!(lit_pixels(&sample(&todo).unwrap()) > 0);
        // A photo frame shows a sample photo filling its body, opaque.
        let photo = sample(&SourceKind::Widget(WidgetConfig::preset(
            WidgetKind::PhotoFrame,
        )))
        .unwrap();
        let (w, h) = (photo.width as usize, photo.height as usize);
        let mid = ((h / 2) * w + w / 2) * 4;
        assert_eq!(photo.rgba[mid + 3], 230);
        assert!(
            lit_pixels(&photo) * 2 > w * h,
            "most of the frame is the photo"
        );
        // An empty message board is shown with a note.
        let empty = WidgetConfig {
            text: String::new(),
            ..WidgetConfig::preset(WidgetKind::MessageBoard)
        };
        let note = sample(&SourceKind::Widget(empty)).unwrap();
        let blank = widget::preview_frame(
            &WidgetConfig {
                text: " ".into(),
                ..WidgetConfig::preset(WidgetKind::MessageBoard)
            },
            note.width,
            note.height,
        );
        assert_ne!(note, blank);
    }

    #[test]
    fn every_other_kind_shows_itself() {
        assert!(sample(&SourceKind::Solid { color: [1.0; 4] }).is_none());
    }

    #[test]
    fn lit_means_bright_and_opaque_enough_to_see() {
        let mut f = Frame::solid(2, 2, [255, 255, 255, 0]);
        assert_eq!(lit_pixels(&f), 0, "clear");
        f.rgba[..4].copy_from_slice(&[10, 10, 10, 255]);
        assert_eq!(lit_pixels(&f), 0, "too dark");
        f.rgba[4..8].copy_from_slice(&[200, 0, 0, 255]);
        assert_eq!(lit_pixels(&f), 1);
    }
}
