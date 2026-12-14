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
use crate::{Frame, FrameSource};
use lumap_core::project::SourceKind;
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
            signal: 78,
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

/// A sample picture of `kind` at work, for the widgets that need something to happen first;
/// `None` for every other kind, which shows itself well enough when simply opened.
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
