//! A widget as it looks at work, for a library tile: a new widget invents nothing on a wall, so
//! its sample words live here and are drawn only in a preview.

use super::{render_widget_frame_live, Boxes, WidgetLive, WidgetTime};
use crate::Frame;
use lumap_core::project::{WidgetConfig, WidgetKind};

/// The words the preview of a widget with none is drawn with.
fn words(kind: WidgetKind) -> &'static str {
    match kind {
        WidgetKind::TodoList => {
            "[x] Scan the living room wall\n[ ] Check the focus on every edge\n\
             [ ] Pick the songs for tonight\n[ ] Go live before the guests arrive"
        }
        WidgetKind::MessageBoard => "Dinner at eight. Back soon!",
        WidgetKind::WeatherLocal => "14 C Clear sky\n11 12 14 15 13 10",
        WidgetKind::DayAgenda => {
            "07:30-08:00 Breakfast\n09:00-12:00 Studio session\n13:00-14:00 Lunch\n\
             18:30-20:00 Show\n21:00-22:00 Wind down"
        }
        WidgetKind::StatusTiles => {
            "Front door: Locked\nLiving room: 21 C\nWasher: Done\nGarage: Open\n\
             Plants: Water today\nNAS: Online"
        }
        WidgetKind::KineticType => {
            "[00:00.00]Light finds the wall\n[00:04.00]Slow and bright\n\
             [00:08.00]The room breathes in\n[00:12.00]And the song goes on"
        }
        _ => "",
    }
}

/// `cfg` with sample words and days where it has none of its own.
#[must_use]
pub fn at_work(cfg: &WidgetConfig) -> WidgetConfig {
    let mut cfg = cfg.clone();
    if cfg.text.is_empty() && cfg.path.trim().is_empty() {
        cfg.text = words(cfg.kind).into();
    }
    if cfg.kind == WidgetKind::HabitGrid && cfg.checkins.is_empty() {
        // Every day but a few of the ten weeks before the sample moment, twelve in a row last.
        let today = super::habit::local_day(&WidgetTime::sample());
        cfg.checkins = (0..70)
            .rev()
            .filter(|back| *back < 12 || back % 5 != 2 && back % 13 != 0)
            .map(|back| super::habit::date_of(today - back))
            .collect();
    }
    cfg
}

/// A widget as it looks at work, for library tiles and gallery thumbnails: drawn with the panel
/// font at [`WidgetTime::sample`], with a song playing, a busy computer, and sample words or a
/// sample photo where it has none.
#[must_use]
pub fn preview_frame(cfg: &WidgetConfig, width: u32, height: u32) -> Frame {
    let font = crate::banner::font();
    let cfg = at_work(cfg);
    let photo = cfg.kind == WidgetKind::PhotoFrame && cfg.path.trim().is_empty();
    let mut frame = if photo {
        Frame::solid(width.max(64), height.max(64), [0; 4])
    } else {
        render_widget_frame_live(
            &cfg,
            width,
            height,
            &WidgetTime::sample(),
            None,
            font.as_ref(),
            &WidgetLive::sample(),
        )
    };
    if photo {
        paint_sample_photo(&mut frame, &cfg);
    }
    frame
}

/// Paints a sample photo, a sunset over hills, where the photo frame lays a photo out.
fn paint_sample_photo(frame: &mut Frame, cfg: &WidgetConfig) {
    let (b, scale) = Boxes::of(frame.width, frame.height, !cfg.title.trim().is_empty());
    let [x0, y0, x1, y1] = b.body.map(|v| v * scale);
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
