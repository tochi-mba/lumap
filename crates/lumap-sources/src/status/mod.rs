//! The device status panel: the laptop's battery, its Wi-Fi and the phone's battery, drawn live
//! in one of four styles, each state with its own motion and each change with a short
//! animation of its own.
//!
//! Readings come from [`crate::live_input::device_status`] (read on a thread, about every 20
//! s); [`state`] turns them into states; each frame the panel is drawn on a light [`canvas`]
//! (anti-aliased shapes with soft glows that fade to black, the numbers in Inter) and squeezed
//! under its brightness cap. Bright parts are kept small: fills are dim, only strokes and
//! numbers are lit, because a bright patch on a wall glares.

pub mod canvas;
mod minimal;
pub mod motion;
mod neon;
mod orb;
mod retro;
pub mod state;
#[cfg(test)]
mod tests;

use crate::live_input::device_status::{Phone, Reading, Readings, SystemReadings};
use crate::widget::layout;
use crate::{Frame, FrameSource};
use ab_glyph::FontRef;
use canvas::{Canvas, Ink};
use lumap_core::project::{DeviceStatus, SourceKind, StatusStyle};
use motion::{Moment, Palette};
use state::{State, Track, Tracker};
use std::sync::Arc;

/// The panel's shorter side, in pixels.
pub const SHORT_SIDE: u32 = 288;
/// Its longer side is at most this many times the shorter.
const LONGEST: f32 = 5.0;
/// Frames drawn a second: the motions are slow, and each frame is drawn on the CPU.
const FPS: f64 = 30.0;

/// What an item is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Thing {
    /// The computer's own battery.
    Laptop,
    /// The Wi-Fi.
    Wifi,
    /// The phone's battery.
    Phone,
}

impl Thing {
    /// Its name on the wall.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Laptop => "LAPTOP",
            Self::Wifi => "WI-FI",
            Self::Phone => "PHONE",
        }
    }
}

/// One item as drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// What it is of.
    pub thing: Thing,
    /// What it is doing.
    pub state: State,
    /// What it did before, while that matters.
    pub from: Option<State>,
    /// When it started, frame-clock seconds.
    pub since: f64,
    /// The charge or the signal, 0 to 100, when known.
    pub percent: Option<u8>,
    /// More to say under it (the network's name or its speed).
    pub detail: Option<String>,
}

impl Item {
    /// An item that has been in `state` for good, at `percent`.
    #[must_use]
    pub fn steady(thing: Thing, state: State, percent: Option<u8>) -> Self {
        Self {
            thing,
            state,
            from: None,
            since: f64::NEG_INFINITY,
            percent,
            detail: None,
        }
    }

    /// The charge or signal as 0 to 1 (0 when unknown).
    #[must_use]
    pub fn level(&self) -> f32 {
        f32::from(self.percent.unwrap_or(0).min(100)) / 100.0
    }

    /// The big number.
    #[must_use]
    pub fn number(&self) -> String {
        match (self.state, self.percent) {
            (State::Offline, _) => "off".into(),
            // Connected, and Windows does not say how well.
            (State::Fine, None) if self.thing == Thing::Wifi => "on".into(),
            (State::NotLinked | State::Unknown, _) | (_, None) => "--".into(),
            (_, Some(p)) => format!("{p}%"),
        }
    }

    /// The line under it: its name and what it is doing.
    #[must_use]
    pub fn label(&self) -> String {
        let mut s = self.thing.name().to_string();
        let more = match &self.detail {
            Some(d) if !self.state.is_dark() => d.clone(),
            _ => self.state.word().to_uppercase(),
        };
        if !more.is_empty() {
            s.push_str("  \u{b7}  ");
            s.push_str(&more);
        }
        s
    }
}

/// The items a panel shows, from the states tracked and the newest reading.
#[must_use]
pub fn items(look: &DeviceStatus, tracker: &Tracker, reading: &Reading) -> Vec<Item> {
    let item = |thing, track: &Track, percent, detail| Item {
        thing,
        state: track.state,
        from: track.from,
        since: track.since,
        percent,
        detail,
    };
    let mut out = Vec::new();
    if look.show_laptop {
        out.push(item(
            Thing::Laptop,
            &tracker.laptop,
            reading.laptop.map(|p| p.percent),
            None,
        ));
    }
    if look.show_wifi {
        let w = reading.wifi.as_ref().filter(|w| w.connected);
        let detail = w.and_then(|w| {
            let name = w.ssid.clone().filter(|_| look.show_ssid);
            name.or_else(|| w.mbps.map(|m| format!("{m:.0} MBPS")))
        });
        out.push(item(
            Thing::Wifi,
            &tracker.wifi,
            w.and_then(|w| w.signal),
            detail,
        ));
    }
    if look.show_phone {
        let percent = match reading.phone {
            Phone::Battery(p) => Some(p.percent),
            Phone::Unknown | Phone::NotLinked => None,
        };
        out.push(item(Thing::Phone, &tracker.phone, percent, None));
    }
    out
}

/// The size a panel of shape `wide` (width over height) is drawn at, `short` on its shorter
/// side.
#[must_use]
pub fn size(wide: f32, short: u32) -> (u32, u32) {
    let s = short as f32;
    let wide = if wide.is_finite() {
        wide.clamp(1.0 / LONGEST, LONGEST)
    } else {
        1.0
    };
    if wide >= 1.0 {
        (((s * wide).round() as u32).max(1), short.max(1))
    } else {
        (short.max(1), ((s / wide).round() as u32).max(1))
    }
}

/// Where an item's parts go: its icon's centre and side, its number's middle and size, and
/// its label's middle and size; `align` is how the text lines up on its x (0 left, 0.5 centre);
/// `room` is how wide its text may be before it is shrunk and then cut short.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    icon: (f32, f32, f32),
    number: (f32, f32),
    number_size: f32,
    label: (f32, f32),
    label_size: f32,
    align: f32,
    room: f32,
}

/// Lays out `n` items on a `w` by `h` panel, in a row or a stack.
fn places(n: usize, w: f32, h: f32, row: bool, labels: bool) -> Vec<Place> {
    let n_f = n.max(1) as f32;
    (0..n)
        .map(|i| {
            let i = i as f32;
            if row {
                let (cw, x) = (w / n_f, w / n_f * i);
                let s = (cw * 0.68)
                    .min(h * if labels { 0.44 } else { 0.54 })
                    .max(12.0);
                let number_size = (h * 0.14).min(cw * 0.2).clamp(10.0, 48.0);
                let label_size = (number_size * 0.36).min(cw * 0.06).max(8.0);
                let icon_y = (h * if labels { 0.32 } else { 0.38 })
                    .min(h - s * 0.5 - number_size * if labels { 2.2 } else { 1.3 })
                    .max(s * 0.5 + 4.0);
                let num_y = (icon_y + s * 0.5 + number_size * 0.95)
                    .min(h - if labels { label_size * 1.8 } else { 4.0 });
                let lbl_y = (num_y + number_size * 0.92).min(h - 4.0);
                Place {
                    icon: (x + cw / 2.0, icon_y, s),
                    number: (x + cw / 2.0, num_y),
                    number_size,
                    label: (x + cw / 2.0, lbl_y),
                    label_size,
                    align: 0.5,
                    room: (cw * 0.9).max(1.0),
                }
            } else {
                let (ch, y) = (h / n_f, h / n_f * i);
                let s = (ch * 0.72).min(w * 0.34).max(12.0);
                let pad = (ch * 0.12).min(w * 0.06);
                let text_x = pad + s + s * 0.28;
                let room = (w - text_x - pad).max(1.0);
                let number_size = (ch * 0.34).min(room * 0.3).clamp(10.0, 48.0);
                let label_size = (number_size * 0.32).min(room * 0.065).max(8.0);
                let mid = y + ch / 2.0;
                let lift = if labels { number_size * 0.32 } else { 0.0 };
                Place {
                    icon: (pad + s / 2.0, mid, s),
                    number: (text_x, (mid - lift).max(y + 4.0)),
                    number_size,
                    label: (text_x, (mid + number_size * 0.58).min(y + ch - 4.0)),
                    label_size,
                    align: 0.0,
                    room,
                }
            }
        })
        .collect()
}

/// Draws one item's icon in `style`.
fn icon(
    c: &mut Canvas,
    style: StatusStyle,
    p: &Palette,
    item: &Item,
    m: &Moment,
    at: (f32, f32, f32),
) {
    match style {
        StatusStyle::Orb => orb::icon(c, p, item, m, at),
        StatusStyle::Minimal => minimal::icon(c, p, item, m, at),
        StatusStyle::Neon => neon::icon(c, p, item, m, at),
        StatusStyle::Retro => retro::icon(c, p, item, m, at),
    }
}

/// Draws the panel at frame-clock time `t`, `short` pixels on its shorter side.
#[must_use]
pub fn draw(
    look: &DeviceStatus,
    items: &[Item],
    t: f64,
    font: Option<&FontRef<'_>>,
    short: u32,
) -> Frame {
    let mut c = Canvas::new(1, 1);
    let mut rgba = Vec::new();
    draw_into(&mut c, &mut rgba, look, items, t, font, short);
    Frame {
        width: c.width,
        height: c.height,
        rgba,
    }
}

fn draw_into(
    c: &mut Canvas,
    rgba: &mut Vec<u8>,
    look: &DeviceStatus,
    items: &[Item],
    t: f64,
    font: Option<&FontRef<'_>>,
    short: u32,
) {
    let (w, h) = size(look.shape(), short);
    c.reset(w, h);
    let palette = Palette::of(look.style, look.color);
    let row = look.layout.is_row(look.shape());
    let labels = look.show_labels && font.is_some();
    for (item, place) in items
        .iter()
        .zip(places(items.len(), w as f32, h as f32, row, labels))
    {
        let mut m = Moment::at(t, item.state, item.from, item.since);
        if look.style == StatusStyle::Neon {
            m.gain = m.changing().map_or(1.0, motion::flicker);
        }
        motion::change(c, &palette, &m, place.icon);
        icon(c, look.style, &palette, item, &m, place.icon);
        let tone = palette.tone(item.state);
        let lit = if item.state.is_dark() { 0.6 } else { 0.95 };
        let number_tone = if matches!(item.state, State::Low | State::Critical) {
            tone
        } else {
            palette.text
        };
        let strength = lit * m.intensity().max(0.55);
        match font {
            Some(f) if look.style != StatusStyle::Retro => {
                let ink = motion::text_ink(look.style, number_tone, strength, place.number_size);
                let number = item.number();
                let size = layout::fit_size(
                    &layout::measure_with(f, -0.02),
                    &number,
                    place.room,
                    place.number_size,
                    place.number_size * 0.5,
                );
                c.text(f, &number, place.number, size, place.align, -0.02, ink);
            }
            _ => {
                let ink =
                    motion::text_ink(StatusStyle::Retro, number_tone, strength, place.number_size);
                retro::lcd(
                    c,
                    &item.number(),
                    place.number,
                    place.number_size,
                    place.align,
                    ink,
                );
            }
        }
        if let (true, Some(f)) = (labels, font) {
            let ink = Ink::new(palette.muted, 0.85 * m.gain);
            let (size, label) = layout::fit_line(
                &layout::measure_with(f, 0.14),
                &item.label(),
                place.room,
                place.label_size,
                place.label_size.min(6.0),
            );
            c.text(f, &label, place.label, size, place.align, 0.14, ink);
        }
    }
    let alpha = look.color.map_or(1.0, |c| {
        if c[3].is_finite() {
            c[3].clamp(0.0, 1.0)
        } else {
            1.0
        }
    });
    c.write_frame_into(look.peak * alpha, rgba);
}

/// A device status panel as a frame source.
pub struct DeviceStatusSource {
    look: DeviceStatus,
    feed: Box<dyn Readings>,
    reading: Reading,
    seen: Option<u64>,
    tracker: Tracker,
    font: Option<FontRef<'static>>,
    canvas: Canvas,
    drawn: Option<(i64, Arc<Frame>)>,
}

impl DeviceStatusSource {
    /// A panel that reads this computer.
    #[must_use]
    pub fn new(look: DeviceStatus) -> Self {
        Self::with_feed(look, Box::new(SystemReadings))
    }

    /// A panel that reads from `feed`.
    #[must_use]
    pub fn with_feed(look: DeviceStatus, feed: Box<dyn Readings>) -> Self {
        Self {
            look,
            feed,
            reading: Reading::unknown(),
            seen: None,
            tracker: Tracker::default(),
            font: crate::banner::font(),
            canvas: Canvas::new(1, 1),
            drawn: None,
        }
    }
}

impl FrameSource for DeviceStatusSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        if let Some((n, r)) = self.feed.latest_since(self.look.show_ssid, self.seen) {
            if self.seen != Some(n) {
                self.seen = Some(n);
                self.reading = r;
            }
        }
        self.tracker.update(&self.reading, t);
        let tick = (t * FPS).floor() as i64;
        if let Some((at, frame)) = &self.drawn {
            if *at == tick {
                return Some(frame.clone());
            }
        }
        let shown = items(&self.look, &self.tracker, &self.reading);
        let (w, h) = size(self.look.shape(), SHORT_SIDE);
        if let Some((at, arc)) = &mut self.drawn {
            if let Some(frame) = Arc::get_mut(arc) {
                if (frame.width, frame.height) == (w, h) {
                    draw_into(
                        &mut self.canvas,
                        &mut frame.rgba,
                        &self.look,
                        &shown,
                        t,
                        self.font.as_ref(),
                        SHORT_SIDE,
                    );
                    *at = tick;
                    return Some(Arc::clone(arc));
                }
            }
        }
        let mut rgba = Vec::new();
        draw_into(
            &mut self.canvas,
            &mut rgba,
            &self.look,
            &shown,
            t,
            self.font.as_ref(),
            SHORT_SIDE,
        );
        let frame = Arc::new(Frame {
            width: self.canvas.width,
            height: self.canvas.height,
            rgba,
        });
        self.drawn = Some((tick, Arc::clone(&frame)));
        Some(frame)
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }

    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::DeviceStatus(look) = kind {
            if *look != self.look {
                self.look = look.clone();
                self.drawn = None;
            }
        }
    }
}
