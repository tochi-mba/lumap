//! The still layer: the part of a widget that stays as it is from one frame to the next (its
//! frame, its title, a ring's track, words that do not change), drawn once and kept, so a
//! moving widget draws only what moves and a still one is not drawn again at all.
//!
//! One layer is kept for each [`super::WidgetSource`], and nothing outside it: it is bounded by
//! one canvas, and it goes with its source from thread to thread. It is kept under a [`Key`]
//! that holds everything a still part is drawn from. The key is compared whole, never hashed,
//! so an old picture is never mistaken for a new one.

use super::{files, habit, WidgetLive, WidgetTime};
use crate::room_light::LightAdaptation;
use crate::status::canvas::Canvas;
use lumap_core::project::{WidgetConfig, WidgetKind};
use lumap_core::sun::SunLocation;

/// Everything a still layer is drawn from. What a kind's still part reads of the time, the
/// music or a file must be in here, or the wall would keep showing the old one.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Key {
    cfg: WidgetConfig,
    size: (u32, u32),
    light: Option<LightAdaptation>,
    lettered: bool,
    place: Option<SunLocation>,
    utc_offset: i32,
    /// The local day or the minute the picture is of, for the kinds that show one; else 0.
    moment: i64,
    /// Words that come from outside the settings: a file's text, the track playing.
    words: [Option<String>; 2],
}

impl Key {
    /// The key of `cfg` drawn at `size` as it is at `time`.
    pub(super) fn of(
        cfg: &WidgetConfig,
        size: (u32, u32),
        light: Option<LightAdaptation>,
        lettered: bool,
        time: &WidgetTime,
        live: &WidgetLive,
    ) -> Self {
        let moment = match cfg.kind {
            WidgetKind::QuoteOfDay | WidgetKind::HabitGrid => habit::local_day(time),
            WidgetKind::MoonSun | WidgetKind::DayAgenda => minute(time),
            _ => 0,
        };
        let words = match cfg.kind {
            WidgetKind::TodoList | WidgetKind::DayAgenda => [files::text_file(&cfg.path), None],
            WidgetKind::AudioScope => {
                let track = live.track.as_ref();
                [
                    track.map(|t| t.title.clone()),
                    track.map(|t| t.artist.clone()),
                ]
            }
            _ => [None, None],
        };
        Self {
            cfg: cfg.clone(),
            size,
            light,
            lettered,
            place: time.place,
            utc_offset: time.utc_offset,
            moment,
            words,
        }
    }
}

/// The local minute `time` falls in, since the epoch.
fn minute(time: &WidgetTime) -> i64 {
    (time.unix + i64::from(time.utc_offset)).div_euclid(60)
}

/// Whether any part of `kind` is drawn again at every redraw. The others are all still layer:
/// their picture stays until their [`Key`] changes.
pub(super) const fn moves(kind: WidgetKind) -> bool {
    match kind {
        WidgetKind::TimerPomodoro
        | WidgetKind::Countdown
        | WidgetKind::PhotoFrame
        | WidgetKind::AudioScope
        | WidgetKind::SystemHud
        | WidgetKind::BreathPacer
        | WidgetKind::KineticType => true,
        WidgetKind::MoonSun
        | WidgetKind::QuoteOfDay
        | WidgetKind::TodoList
        | WidgetKind::MessageBoard
        | WidgetKind::WeatherLocal
        | WidgetKind::HabitGrid
        | WidgetKind::DayAgenda
        | WidgetKind::StatusTiles => false,
    }
}

/// The one still layer a widget keeps.
#[derive(Default)]
pub(super) struct StillLayer {
    kept: Option<(Key, Canvas)>,
    drawn: u64,
}

impl StillLayer {
    /// The layer for `key`: the one kept when it was drawn for the same key, else a dark canvas
    /// that `draw` has drawn on, kept in its place. Also says whether it was drawn just now.
    pub(super) fn get(&mut self, key: Key, draw: impl FnOnce(&mut Canvas)) -> (&Canvas, bool) {
        let before = self.drawn;
        let kept = match self.kept.take() {
            Some((old, canvas)) if old == key => (old, canvas),
            _ => {
                let mut canvas = Canvas::new(key.size.0, key.size.1);
                draw(&mut canvas);
                self.drawn += 1;
                (key, canvas)
            }
        };
        let fresh = self.drawn != before;
        (&self.kept.insert(kept).1, fresh)
    }

    /// How many times a layer has been drawn.
    pub(super) fn drawn(&self) -> u64 {
        self.drawn
    }
}

/// A canvas with `layer` on it, to draw what moves over. The still light is always laid down
/// first, so a picture made from a kept layer is the same, bit for bit, as one drawn whole.
pub(super) fn canvas_over(layer: &Canvas) -> Canvas {
    let mut canvas = Canvas::new(layer.width, layer.height);
    for y in 0..layer.height {
        canvas.add_row_from(layer, (0, layer.width), y, y, 1.0);
    }
    canvas
}
